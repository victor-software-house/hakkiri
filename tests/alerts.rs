//! Alerts: the alerts scenarios of the rule-engine change, the `existence`
//! scenarios of its match checks, and the long-input scenarios.
//!
//! Each test loads rules, lints one input, and checks the alerts.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

#[path = "alerts/formats.rs"]
mod formats;
#[path = "alerts/rules.rs"]
mod rules;

use std::error::Error;
use std::path::Path;
use std::time::{Duration, Instant};

use ctl_core::{formatdoc, indoc};
use hakkiri::alert::Alert;
use hakkiri::engine::lint;
use hakkiri::rule::{Level, Rule};
use hakkiri::{Language, parse};

type TestResult = Result<(), Box<dyn Error>>;

/// The alerts of the rules, each a name and a rule file, in the file `file`.
fn alerts(rules: &[(&str, &str)], file: &str, source: &str) -> Result<Vec<Alert>, Box<dyn Error>> {
    let rules = rules
        .iter()
        .map(|(name, text)| Rule::from_text(name, "Team/Rule.yml", text))
        .collect::<Result<Vec<_>, _>>()?;
    let path = Path::new(file);
    let language = Language::from_path(path).ok_or("a file with an unknown extension")?;
    let own = langdex::by_path(file);
    Ok(lint(
        &rules,
        &parse(language, source)?,
        source,
        own.as_slice(),
    )?)
}

/// The alerts of one rule in a Markdown file.
fn markdown(rule: &str, source: &str) -> Result<Vec<Alert>, Box<dyn Error>> {
    alerts(&[("Team.Rule", rule)], "a.md", source)
}

/// What an alert names about its place: line, first and last column.
fn place(alert: &Alert) -> (usize, usize, usize) {
    (alert.line, alert.first_column, alert.last_column)
}

/// The line and column of the last character of an alert's match.
fn end(alert: &Alert) -> (usize, usize) {
    (alert.last_line, alert.last_column)
}

/// The messages of the alerts that the `sequence` rule with `message` gives
/// for `tokens` in the Markdown `source`.
fn sequence_messages(
    message: &str,
    tokens: &str,
    source: &str,
) -> Result<Vec<String>, Box<dyn Error>> {
    let rule = formatdoc!(
        "
        extends: sequence
        message: \"{message}\"
        tokens: {tokens}
    "
    );
    Ok(markdown(&rule, source)?
        .into_iter()
        .map(|alert| alert.message)
        .collect())
}

/// The lines of the Rust file `source` where a `text` rule flags `curl`, which
/// is every `curl` that is prose and none that sits in a fenced block.
fn curl_lines(source: &str) -> Result<Vec<usize>, Box<dyn Error>> {
    let rule = indoc! {"
        extends: existence
        message: m
        scope: text
        tokens: [curl]
    "};
    let found = alerts(&[("Team.Text", rule)], "a.rs", source)?;
    Ok(found.iter().map(|alert| alert.line).collect())
}

/// The rule of `token` over `max` and `min`, counting what a message names.
fn occurrence(token: &str, bound: &str) -> String {
    formatdoc!(
        "
        extends: occurrence
        message: \"%d found\"
        {bound}
        token: {token}
    "
    )
}

/// The rules the long-input tests run together: one of each check type.
const MARKER_RULES: [(&str, &str); 4] = [
    (
        "Team.Existence",
        indoc! {"
            extends: existence
            message: m
            tokens: [marker]
            exceptions: ['a a']
        "},
    ),
    (
        "Team.Substitution",
        indoc! {"
            extends: substitution
            message: \"Use '%s' instead of '%s'.\"
            swap: {marker: signpost}
        "},
    ),
    (
        "Team.Metric",
        indoc! {"
            extends: metric
            message: \"%s words\"
            formula: words
            condition: '> 1'
        "},
    ),
    (
        "Team.Occurrence",
        indoc! {"
            extends: occurrence
            message: \"%d markers\"
            max: 1
            min: 2
            token: marker
        "},
    ),
];

/// How many alerts of each rule the alerts hold.
fn per_rule(found: &[Alert]) -> Vec<(&str, usize)> {
    MARKER_RULES
        .iter()
        .map(|(name, _)| {
            (
                *name,
                found.iter().filter(|alert| alert.rule == *name).count(),
            )
        })
        .collect()
}

/// A rule that flags `very`.
const VERY: &str = indoc! {"
    extends: existence
    message: \"Drop '%s'.\"
    level: error
    tokens: [very]
"};

/// The line and first column of each alert of `VERY` in `source`, a file named
/// `file`.
fn very_in(file: &str, source: &str) -> Result<Vec<(usize, usize)>, Box<dyn Error>> {
    let found = alerts(&[("Team.Very", VERY)], file, source)?;
    Ok(found
        .iter()
        .map(|alert| (alert.line, alert.first_column))
        .collect())
}

#[test]
fn a_word_in_a_sentence() -> TestResult {
    let found = alerts(
        &[(
            "Team.Very",
            indoc! {"
                extends: existence
                message: \"Drop '%s'.\"
                level: error
                tokens: [very]
            "},
        )],
        "a.md",
        "It is very good.",
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(alert.rule, "Team.Very");
    assert_eq!(alert.level, Level::Error);
    assert_eq!(alert.message, "Drop 'very'.");
    assert_eq!(place(alert), (1, 7, 10));
    assert_eq!(alert.matched, "very");
    Ok(())
}

#[test]
fn a_rule_sets_a_link_and_a_description() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            description: \"Drop '%s' for a plainer word.\"
            link: https://example.test/very
            tokens: [very]
        "},
        "It is very good.",
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(alert.description, "Drop 'very' for a plainer word.");
    assert_eq!(alert.link, "https://example.test/very");
    Ok(())
}

#[test]
fn a_letter_with_an_accent_before_the_match() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: [very]
        "},
        "Café very good.",
    )?;
    assert_eq!(found.iter().map(place).collect::<Vec<_>>(), [(1, 6, 9)]);
    Ok(())
}

#[test]
fn an_indented_doc_comment() -> TestResult {
    let found = alerts(
        &[(
            "Team.Rule",
            indoc! {"
                extends: existence
                message: m
                scope: text.comment
                tokens: [marker]
            "},
        )],
        "a.rs",
        indoc! {"
            fn a() {}
                /// A marker.
        "},
    )?;
    assert_eq!(found.iter().map(place).collect::<Vec<_>>(), [(2, 11, 16)]);
    Ok(())
}

#[test]
fn a_percent_sign() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: \"'%s' is 100%% filler.\"
            ignorecase: true
            tokens: [basically]
        "},
        "Basically, yes.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["'Basically' is 100% filler."]
    );
    Ok(())
}

#[test]
fn values_taken_by_number() -> TestResult {
    assert_eq!(
        sequence_messages(
            "'%[2]s' follows '%[1]s'.",
            "[{pattern: your}, {pattern: self}]",
            "Do it your self.",
        )?,
        ["'self' follows 'your'."]
    );
    Ok(())
}

#[test]
fn a_plain_verb_after_an_indexed_one() -> TestResult {
    assert_eq!(
        sequence_messages(
            "%[2]s %s %[1]s %s.",
            "[{pattern: red}, {pattern: green}, {pattern: blue}]",
            "Paint it red green blue today.",
        )?,
        ["green blue red green."]
    );
    Ok(())
}

#[test]
fn a_value_used_twice() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: \"'%[1]s' twice: '%[1]s'.\"
            tokens: [very]
        "},
        "It is very good.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["'very' twice: 'very'."]
    );
    Ok(())
}

#[test]
fn a_verb_with_no_value() -> TestResult {
    assert_eq!(
        sequence_messages(
            "[%[3]s][%[0]s][%s]",
            "[{pattern: red}, {pattern: green}]",
            "Paint it red green today.",
        )?,
        ["[][][]"]
    );
    Ok(())
}

#[test]
fn a_bracket_that_is_no_verb_stays_as_written() -> TestResult {
    assert_eq!(
        sequence_messages(
            "%[x]s %[1]d %[1 %[ %",
            "[{pattern: red}]",
            "Paint it red today.",
        )?,
        ["%[x]s %[1]d %[1 %[ %"]
    );
    Ok(())
}

#[test]
fn a_fence_in_doc_comments_stays_open_across_a_blank_line() -> TestResult {
    let lines = curl_lines(indoc! {"
        /// ```sh

        /// curl it
        /// ```
        fn f() {}
    "})?;
    assert_eq!(lines, Vec::<usize>::new());
    Ok(())
}

#[test]
fn a_fence_does_not_cross_a_line_of_code_or_a_plain_comment() -> TestResult {
    let lines = curl_lines(indoc! {"
        /// ```sh
        /// curl a
        fn f() {}

        /// curl b
        fn g() {}
    "})?;
    assert_eq!(lines, [5]);
    let lines = curl_lines(indoc! {"
        // ```sh

        // curl c
        // ```
        fn h() {}
    "})?;
    assert_eq!(lines, [3]);
    Ok(())
}

#[test]
fn a_match_across_markup_ends_at_its_last_character() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: ['very easy']
        "},
        "**very** easy",
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(alert.matched, "very easy");
    assert_eq!(place(alert), (1, 3, 13));
    assert_eq!(end(alert), (1, 13));
    Ok(())
}

#[test]
fn a_match_that_ends_in_a_wide_character() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: ['café']
        "},
        "Un café.",
    )?;
    assert_eq!(found.iter().map(place).collect::<Vec<_>>(), [(1, 4, 7)]);
    assert_eq!(found.iter().map(end).collect::<Vec<_>>(), [(1, 7)]);
    Ok(())
}

#[test]
fn a_zero_width_match_ends_where_it_starts() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            nonword: true
            tokens: ['(?=b)']
        "},
        "abc",
    )?;
    assert_eq!(found.iter().map(place).collect::<Vec<_>>(), [(1, 2, 2)]);
    assert_eq!(found.iter().map(end).collect::<Vec<_>>(), [(1, 2)]);
    Ok(())
}

#[test]
fn a_match_across_a_line_break() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: \"'%s'\"
            tokens: ['very good']
        "},
        indoc! {"
            It is very
            good."},
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(alert.message, "'very good'");
    assert_eq!(
        alert.matched,
        indoc! {"
        very
        good"}
    );
    assert_eq!((alert.line, alert.first_column), (1, 7));
    assert_eq!(end(alert), (2, 4));
    Ok(())
}

#[test]
fn a_match_across_a_line_break_and_markup() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: ['very good']
        "},
        indoc! {"
            It is **very
            good** here."},
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(
        alert.matched,
        indoc! {"
        very
        good"}
    );
    assert_eq!((alert.line, alert.first_column), (1, 9));
    assert_eq!(end(alert), (2, 4));
    Ok(())
}

#[test]
fn a_match_across_three_lines() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: ['a b c']
        "},
        indoc! {"
            x a
            b
            c y"},
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!((alert.line, alert.first_column), (1, 3));
    assert_eq!(end(alert), (3, 1));
    Ok(())
}

#[test]
fn two_rules_on_one_line() -> TestResult {
    let flag = |token: &str| {
        formatdoc!(
            "
        extends: existence
        message: m
        tokens: [{token}]
    "
        )
    };
    let (b, a) = (flag("good"), flag("very"));
    let found = alerts(
        &[("Team.B", &b), ("Team.A", &a)],
        "a.md",
        "It is very good.",
    )?;
    assert_eq!(
        found
            .iter()
            .map(|alert| (alert.rule.as_str(), alert.first_column))
            .collect::<Vec<_>>(),
        [("Team.A", 7), ("Team.B", 12)]
    );
    Ok(())
}
