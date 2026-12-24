use indoc::indoc;

use boa_macros::js_str;

use crate::{TestAction, run_test_actions};

// Intl.DateTimeFormat tests

#[cfg(feature = "intl_bundled")]
#[test]
fn dtf_basic() {
    run_test_actions([
        TestAction::run(indoc! {"
            // Setup date
            const date = new Date(Date.UTC(2020, 11, 20, 3, 23, 16, 738));

            let formatter = new Intl.DateTimeFormat('en-US');
            let result = formatter.format(date);
        "}),
        TestAction::assert_eq("result === '12/20/20'", true),
    ]);
    run_test_actions([
        TestAction::run(indoc! {"
            // Setup date
            const date = new Date(Date.UTC(2020, 11, 20, 3, 23, 16, 738));

            let formatter = new Intl.DateTimeFormat('en-US', { dateStyle: 'full' });
            let result = formatter.format(date);
        "}),
        TestAction::assert_eq("result === 'Sunday, December 20, 2020'", true),
    ]);
    run_test_actions([
        TestAction::run(indoc! {"
            // Setup date
            const date = new Date(Date.UTC(2020, 11, 20, 3, 23, 16, 738));

            let formatter = new Intl.DateTimeFormat('en-GB');
            let result = formatter.format(date);
        "}),
        TestAction::assert_eq("result === '20/12/2020'", true),
    ]);
    run_test_actions([
        TestAction::run(indoc! {"
            // Setup date
            const date = new Date(Date.UTC(2020, 11, 20, 3, 23, 16, 738));

            let formatter = new Intl.DateTimeFormat('en-GB', {
                dateStyle: 'full',
                timeStyle: 'long',
            });
            let result = formatter.format(date);
        "}),
        TestAction::assert_eq("result === 'Sunday, 20 December 2020 at 03:23:16'", true),
    ]);
    run_test_actions([
        TestAction::run(indoc! {"
            // Setup date
            const date = new Date(Date.UTC(2020, 11, 20, 3, 23, 16, 738));

            let formatter = new Intl.DateTimeFormat('en-GB', {
                dateStyle: 'full',
                timeStyle: 'long',
                timeZone: 'Australia/Sydney',
            });
            let result = formatter.format(date);
        "}),
        TestAction::assert_eq("result === 'Sunday, 20 December 2020 at 14:23:16'", true),
    ]);
}

#[cfg(feature = "intl_bundled")]
#[test]
fn date_to_locale_string() {
    run_test_actions([
        TestAction::run(indoc! {"
            // Setup date
            const date = new Date(Date.UTC(2021, 3, 12, 6, 7));

            let result = date.toLocaleString('en-US', { dateStyle: 'short' });
        "}),
        TestAction::assert_eq("result === '4/12/21'", true),
    ]);
    run_test_actions([
        TestAction::run(indoc! {"
            // Setup date
            const date = new Date(Date.UTC(2021, 3, 12, 6, 7));

            let result = date.toLocaleString('en-US', { timeStyle: 'short' });
        "}),
        TestAction::assert_eq("result === '6:07\u{202f}AM'", true),
    ]);
}

#[cfg(feature = "intl_bundled")]
#[test]
fn dtf_ctor_observable_behavior() {
    run_test_actions([
        TestAction::run(indoc! {"
            const expected = [];

            const proxyConstructor = new Proxy(Intl.DateTimeFormat, {
              get(target, prop) {
                if (prop === 'prototype') {
                  expected.push('prototype-access');
                }
                return target[prop];
              }
            });

            try {
              new proxyConstructor('en', { timeZone: 'Invalid/Zone' });
            } catch (e) {
              expected.push('error-thrown');
            }
        "}),
        TestAction::assert_eq("expected.length === 2", true),
        TestAction::assert_eq("expected[0] === 'prototype-access'", true),
        TestAction::assert_eq("expected[1] === 'error-thrown'", true),
    ]);
}

#[cfg(feature = "intl_bundled")]
#[test]
fn dtf_time_fields_without_hour() {
    run_test_actions([
        TestAction::run(indoc! {"
            // 13:02:03.567
            const time = Date.UTC(2020, 0, 1, 13, 2, 3, 567);
            const format = (options, locale = 'en-US') =>
                new Intl.DateTimeFormat(locale, { ...options, timeZone: 'UTC' }).format(time);
        "}),
        TestAction::assert_eq(
            "format({ minute: '2-digit', second: '2-digit' })",
            js_str!("02:03"),
        ),
        TestAction::assert_eq("format({ minute: 'numeric' })", js_str!("2")),
        TestAction::assert_eq("format({ second: '2-digit' })", js_str!("3")),
        TestAction::assert_eq("format({ fractionalSecondDigits: 3 })", js_str!("567")),
        TestAction::assert_eq(
            "format({ second: 'numeric', fractionalSecondDigits: 2 })",
            js_str!("3.56"),
        ),
        TestAction::assert_eq(
            "format({ minute: 'numeric', fractionalSecondDigits: 1 })",
            js_str!("02:03.5"),
        ),
        TestAction::assert_eq(
            "format({ minute: 'numeric', second: 'numeric', fractionalSecondDigits: 3 }, 'de')",
            js_str!("02:03,567"),
        ),
        TestAction::assert_eq("format({ minute: 'numeric' }, 'ar-EG')", js_str!("٢")),
        TestAction::assert_eq(
            "new Date(time).toLocaleTimeString('en-US', { second: 'numeric', timeZone: 'UTC' })",
            js_str!("3"),
        ),
    ]);
}

#[cfg(feature = "intl_bundled")]
#[test]
fn dtf_time_fields_format_to_parts_and_range() {
    run_test_actions([
        TestAction::run(indoc! {"
            const time = Date.UTC(2020, 0, 1, 13, 2, 3, 567);
            const formatter = new Intl.DateTimeFormat('en-US', {
                minute: 'numeric',
                second: 'numeric',
                fractionalSecondDigits: 2,
                timeZone: 'UTC',
            });
            const parts = formatter.formatToParts(time)
                .map(({ type, value }) => `${type}=${value}`)
                .join(' ');
        "}),
        TestAction::assert_eq(
            "parts",
            js_str!("minute=02 literal=: second=03 literal=. fractionalSecond=56"),
        ),
        TestAction::assert_eq("formatter.formatRange(time, time + 1)", js_str!("02:03.56")),
        TestAction::assert_eq(
            "formatter.formatRange(time, time + 1000)",
            js_str!("02:03.56\u{2009}–\u{2009}02:04.56"),
        ),
    ]);
}

#[cfg(feature = "intl_bundled")]
#[test]
fn dtf_day_period() {
    run_test_actions([
        TestAction::run(indoc! {"
            const format = (hour, options, minute = 0) =>
                new Intl.DateTimeFormat('en-US', { ...options, timeZone: 'UTC' })
                    .format(Date.UTC(2020, 0, 1, hour, minute));
        "}),
        TestAction::assert_eq(
            "[0, 11, 12, 13, 18, 21].map(h => format(h, { dayPeriod: 'short' })).join()",
            js_str!("in the morning,in the morning,noon,in the afternoon,in the evening,at night"),
        ),
        TestAction::assert_eq("format(12, { dayPeriod: 'narrow' })", js_str!("n")),
        TestAction::assert_eq(
            "format(13, { dayPeriod: 'long', hourCycle: 'h23' })",
            js_str!("in the afternoon"),
        ),
        TestAction::assert_eq(
            "format(13, { dayPeriod: 'short', hour: 'numeric' })",
            js_str!("1 in the afternoon"),
        ),
        TestAction::assert_eq(
            "format(12, { dayPeriod: 'short', hour: 'numeric', minute: 'numeric' }, 30)",
            js_str!("12:30 in the afternoon"),
        ),
    ]);
}
