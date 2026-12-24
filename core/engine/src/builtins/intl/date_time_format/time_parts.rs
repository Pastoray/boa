//! Splits formatted dates into parts, and covers the requests that ICU4X
//! cannot express: time fields without the hour, and `dayPeriod`.

use std::fmt;

use icu_calendar::Iso;
use icu_datetime::provider::{pattern::GenericPatternItem, range_patterns};
use icu_provider::{DataIdentifierBorrowed, DataLocale, DataProvider, DataRequest};
use icu_time::{TimeZoneInfo, ZonedDateTime, zone::models::AtTime};
use writeable::{Part as WriteablePart, PartsWrite, Writeable};

use super::{
    DateTimeFormat,
    options::{DayPeriod, PartialTime},
};
use crate::{Context, JsResult, JsString, error::JsNativeError, js_error};

/// The `type` and `value` of a formatted part.
pub(super) type Part = (&'static str, String);

/// Collects the parts written by ICU4X.
struct PartsCollector {
    kind: &'static str,
    parts: Vec<Part>,
}

impl fmt::Write for PartsCollector {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        match self.parts.last_mut() {
            Some((kind, value)) if *kind == self.kind => value.push_str(s),
            _ if !s.is_empty() => self.parts.push((self.kind, s.to_owned())),
            _ => {}
        }
        Ok(())
    }
}

impl PartsWrite for PartsCollector {
    type SubPartsWrite = Self;

    fn with_part(
        &mut self,
        part: WriteablePart,
        mut f: impl FnMut(&mut Self) -> fmt::Result,
    ) -> fmt::Result {
        let parent = self.kind;
        // ICU4X nests the fraction and its separator inside of the second.
        self.kind = match part {
            icu_decimal::parts::DECIMAL if parent == "second" => "literal",
            icu_decimal::parts::FRACTION if parent == "second" => "fractionalSecond",
            _ if part.category == "datetime" => part.value,
            _ => parent,
        };
        let result = f(self);
        self.kind = parent;
        result
    }
}

/// Returns the width of the flexible day period (e.g. "in the morning") to use
/// instead of AM/PM.
///
/// ICU4X doesn't provide these names, so only English is supported.
fn flexible_day_period(dtf: &DateTimeFormat) -> Option<DayPeriod> {
    dtf.day_period
        .filter(|_| dtf.locale.id.language.as_str() == "en")
}

/// Returns `true` if the output of `dtf` differs from the one of ICU4X.
pub(super) fn needs_adjustment(dtf: &DateTimeFormat) -> bool {
    dtf.partial_time.is_some() || flexible_day_period(dtf).is_some()
}

/// Formats `local_time` into a list of parts.
pub(super) fn format_to_parts(
    dtf: &DateTimeFormat,
    local_time: &ZonedDateTime<Iso, TimeZoneInfo<AtTime>>,
) -> JsResult<Vec<Part>> {
    let mut collector = PartsCollector {
        kind: "literal",
        parts: Vec::new(),
    };
    dtf.formatter
        .format(local_time)
        .write_to_parts(&mut collector)
        .map_err(|e| JsNativeError::typ().with_message(e.to_string()))?;
    let mut parts = collector.parts;

    if let Some(width) = flexible_day_period(dtf) {
        use_flexible_day_period(&mut parts, width, local_time);
    }

    match dtf.partial_time {
        Some(PartialTime::DayPeriodOnly) => parts.retain(|(kind, _)| *kind == "dayPeriod"),
        Some(PartialTime::WithoutHour {
            minute,
            second,
            fraction,
        }) => {
            let requested = |(kind, _): &Part| match *kind {
                "minute" => minute,
                "second" => second,
                "fractionalSecond" => fraction,
                _ => false,
            };
            // The requested fields are contiguous, so this keeps their separators.
            if let Some(end) = parts.iter().rposition(requested) {
                parts.truncate(end + 1);
            }
            if let Some(start) = parts.iter().position(requested) {
                parts.drain(..start);
            }
            // A minute or second is only zero-padded when both are shown.
            if !(minute && second) {
                for (kind, value) in &mut parts {
                    let number = match *kind {
                        "minute" => local_time.time.minute.number(),
                        "second" => local_time.time.second.number(),
                        _ => continue,
                    };
                    if number < 10 && value.chars().count() == 2 {
                        value.remove(0);
                    }
                }
            }
        }
        None => {}
    }

    Ok(parts)
}

/// Replaces AM/PM with the English names from [CLDR's day period rules][rules].
///
/// [rules]: https://unicode.org/reports/tr35/tr35-dates.html#Day_Period_Rule_Sets
fn use_flexible_day_period(
    parts: &mut [Part],
    width: DayPeriod,
    local_time: &ZonedDateTime<Iso, TimeZoneInfo<AtTime>>,
) {
    let Some(index) = parts.iter().position(|(kind, _)| *kind == "dayPeriod") else {
        return;
    };
    let time = &local_time.time;
    let shows = |field| parts.iter().any(|(kind, _)| *kind == field);
    // "noon" only applies if every displayed field after the hour is zero.
    let is_noon = time.hour.number() == 12
        && (!shows("minute") || time.minute.number() == 0)
        && (!shows("second") || time.second.number() == 0)
        && (!shows("fractionalSecond") || time.subsecond.number() == 0);

    let name = match time.hour.number() {
        _ if is_noon && matches!(width, DayPeriod::Narrow) => "n",
        _ if is_noon => "noon",
        0..12 => "in the morning",
        12..18 => "in the afternoon",
        18..21 => "in the evening",
        _ => "at night",
    };
    name.clone_into(&mut parts[index].1);

    // The AM/PM patterns use a narrow no-break space, which the longer names don't.
    if let Some((_, space)) = index.checked_sub(1).map(|i| &mut parts[i])
        && space.chars().all(char::is_whitespace)
    {
        " ".clone_into(space);
    }
}

/// Joins two formatted dates with the locale's fallback range pattern.
pub(super) fn join_range(
    dtf: &DateTimeFormat,
    start: JsString,
    end: &JsString,
    context: &mut Context,
) -> JsResult<JsString> {
    if start == *end {
        return Ok(start);
    }

    let locale = DataLocale::from(&dtf.locale.id);
    let glue = DataProvider::<range_patterns::DatetimePatternsRangeGlueV1>::load(
        context.intl_provider(),
        DataRequest {
            id: DataIdentifierBorrowed::for_locale(&locale),
            ..Default::default()
        },
    )
    .map_err(|e| js_error!(RangeError: "failed to load range pattern: {}", e))?;

    let mut result = Vec::new();
    for item in glue.payload.get().pattern.items.iter() {
        match item {
            GenericPatternItem::Placeholder(0) => result.extend(start.iter()),
            GenericPatternItem::Placeholder(_) => result.extend(end.iter()),
            GenericPatternItem::Literal(c) => {
                result.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            }
        }
    }
    Ok(JsString::from(&result[..]))
}
