//! Long inputs: the four check types of the `pattern-and-readability-checks`
//! change.
//! It also covers `capitalization`, `sequence`, and `spelling` with `affix`.
//! The inputs are a line of 50,000 characters and a file of 60,000 lines.
//!
//! Each test lints one input with one set of rules.
//! The sets are:
//!
//! - `consistency`, `conditional`, `repetition` and `readability`
//! - `capitalization` and `sequence`
//! - `spelling`, and an `existence` and a `substitution` rule that read `affix`
//!
//! Each test checks the alerts each rule gives, and prints the time of the run.
//!
//! One more test reads a single sentence of 50,000 characters with a
//! `sequence` rule.
//! There the walk starts once for each word the anchor accepts.
//!
//! The last test lints a long file with the `BareURL` rule of `ProseStyle`
//! v0.0.16.
//! That rule reached the backtrack limit at 1:1 under hakkiri 0.0.6 with the
//! rule of `ProseStyle` v0.0.14.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

use std::error::Error;
use std::fmt::Write as _;
use std::slice;
use std::time::{Duration, Instant};

use ctl_core::indoc;
use hakkiri::alert::Alert;
use hakkiri::engine::lint;
use hakkiri::rule::Rule;
use hakkiri::{Language, parse};
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

/// The four rules, as a name and a rule file.
const RULES: [(&str, &str); 4] = [
    (
        "Team.Consistency",
        indoc! {"
            extends: consistency
            message: m
            either: {words: terms}
        "},
    ),
    (
        "Team.Conditional",
        indoc! {"
            extends: conditional
            message: m
            first: '\\bSome\\b'
            second: 'application programming interface'
        "},
    ),
    (
        "Team.Repetition",
        indoc! {"
            extends: repetition
            message: m
            ignorecase: true
            alpha: true
            tokens: ['[^\\s.!?]+']
        "},
    ),
    (
        "Team.Readability",
        indoc! {"
            extends: readability
            message: m
            metrics: [Flesch-Kincaid]
            grade: -100
        "},
    ),
];

/// How many alerts each rule gave, in the order of [`RULES`].
fn per_rule(alerts: &[Alert]) -> Vec<usize> {
    RULES
        .iter()
        .map(|(name, _)| alerts.iter().filter(|alert| alert.rule == *name).count())
        .collect()
}

/// The alerts of the four rules in `source`, and the time the lint took.
fn lint_four(source: &str) -> Result<Vec<Alert>, Box<dyn Error>> {
    let rules = RULES
        .iter()
        .map(|(name, text)| Rule::from_text(name, "Team/Rule.yml", text))
        .collect::<Result<Vec<_>, _>>()?;
    let tree = parse(Language::Markdown, source)?;
    let start = Instant::now();
    let alerts = lint(&rules, &tree, source, tree.language.langdex().as_slice())?;
    eprintln!("{} alerts in {:?}", alerts.len(), start.elapsed());
    Ok(alerts)
}

#[test]
fn a_line_of_fifty_thousand_characters() -> TestResult {
    let unit = "Some words are here. Some terms are the the there. ";
    let repeats = 50_000 / unit.len() + 1;
    let source = format!("{}\n", unit.repeat(repeats));
    assert!(source.len() >= 50_000);
    let alerts = lint_four(&source)?;
    assert_eq!(per_rule(&alerts), [1, 2 * repeats, repeats, 1]);
    Ok(())
}

#[test]
fn a_file_of_sixty_thousand_lines() -> TestResult {
    let source = indoc! {"
        Some words are here.
        Some terms are the the there.
    "}
    .repeat(30_000);
    let alerts = lint_four(&source)?;
    assert_eq!(per_rule(&alerts), [1, 60_000, 30_000, 1]);
    Ok(())
}

/// The `capitalization` and `sequence` rules, as a name and a rule file.
const CASE_RULES: [(&str, &str); 2] = [
    (
        "Team.Capitalization",
        indoc! {"
            extends: capitalization
            message: m
            match: $upper
        "},
    ),
    (
        "Team.Sequence",
        indoc! {"
            extends: sequence
            message: m
            tokens: [{pattern: the}, {pattern: the}]
        "},
    ),
];

/// How many alerts `rule` gave.
fn count(alerts: &[Alert], rule: &str) -> usize {
    alerts.iter().filter(|alert| alert.rule == rule).count()
}

/// The alerts of `rules` in `source`, and the time the lint took.
fn lint_rules(
    rules: &[(&str, &str)],
    source: &str,
) -> Result<(Vec<Alert>, Duration), Box<dyn Error>> {
    let rules = rules
        .iter()
        .map(|(name, text)| Rule::from_text(name, "Team/Rule.yml", text))
        .collect::<Result<Vec<_>, _>>()?;
    let tree = parse(Language::Markdown, source)?;
    let start = Instant::now();
    let alerts = lint(&rules, &tree, source, tree.language.langdex().as_slice())?;
    let took = start.elapsed();
    eprintln!("{} alerts in {took:?}", alerts.len());
    Ok((alerts, took))
}

#[test]
fn case_and_sequence_over_a_line_of_fifty_thousand_characters() -> TestResult {
    let unit = "Some words are here. Some terms are the the there. ";
    let repeats = 50_000 / unit.len() + 1;
    let source = format!("{}\n", unit.repeat(repeats));
    let (alerts, _) = lint_rules(&CASE_RULES, &source)?;
    assert_eq!(count(&alerts, "Team.Capitalization"), 1);
    assert_eq!(count(&alerts, "Team.Sequence"), repeats);
    Ok(())
}

#[test]
fn case_and_sequence_over_a_file_of_sixty_thousand_lines() -> TestResult {
    let source = indoc! {"
        Some words are here.
        Some terms are the the there.
    "}
    .repeat(30_000);
    let (alerts, _) = lint_rules(&CASE_RULES, &source)?;
    assert_eq!(count(&alerts, "Team.Capitalization"), 1);
    assert_eq!(count(&alerts, "Team.Sequence"), 30_000);
    Ok(())
}

#[test]
fn a_sentence_of_fifty_thousand_characters() -> TestResult {
    let words = 50_000 / "go ".len() + 1;
    let source = format!("{}\n", "go ".repeat(words));
    let rules = [(
        "Team.Sequence",
        indoc! {"
            extends: sequence
            message: m
            tokens: [{pattern: go}]
        "},
    )];
    let (alerts, took) = lint_rules(&rules, &source)?;
    assert_eq!(count(&alerts, "Team.Sequence"), words);
    assert!(took < Duration::from_secs(20), "took {took:?}");
    Ok(())
}

/// The `spelling` rule, and the `existence` and `substitution` rules that
/// read `affix`, as a name and a rule file.
const SPELLING_RULES: [(&str, &str); 3] = [
    (
        "Team.Spelling",
        indoc! {"
        extends: spelling
        message: m
    "},
    ),
    (
        "Team.Existence",
        indoc! {"
            extends: existence
            message: m
            affix: en_US-web
            tokens: [utilize/DSG]
        "},
    ),
    (
        "Team.Substitution",
        indoc! {"
            extends: substitution
            message: m
            affix: en_US-web
            swap: {approve/DSG: okay}
        "},
    ),
];

#[rstest]
fn spelling_and_affix_over_a_line_of_fifty_thousand_characters(
    #[values("Team.Spelling", "Team.Existence", "Team.Substitution")] name: &str,
) -> TestResult {
    let unit = "We utilize it, then blorft the approved one. ";
    let repeats = 50_000 / unit.len() + 1;
    let source = format!("{}\n", unit.repeat(repeats));
    let (alerts, _) = lint_rules(&SPELLING_RULES, &source)?;
    assert_eq!(count(&alerts, name), repeats, "{name}");
    Ok(())
}

#[rstest]
fn spelling_and_affix_over_a_file_of_sixty_thousand_lines(
    #[values("Team.Spelling", "Team.Existence", "Team.Substitution")] name: &str,
) -> TestResult {
    let source = indoc! {"
        We utilize it.
        Then blorft the approved one.
    "}
    .repeat(30_000);
    let (alerts, _) = lint_rules(&SPELLING_RULES, &source)?;
    assert_eq!(count(&alerts, name), 30_000, "{name}");
    Ok(())
}

/// The `BareURL` rule of `ProseStyle` v0.0.16, which reads the address of each
/// link and alt text.
const BARE_URL: &str = indoc! {"
    extends: existence
    message: \"Bare URL '%s'\"
    level: error
    scope:
      - link
      - alt
    nonword: true
    raw:
      - 'https?://[^\\s<>]*[^\\s<>.,;:!?\"'']'
"};

#[test]
fn a_long_file_with_bare_urls_lints_each_one() -> TestResult {
    let rule = Rule::from_text("ProseStyle.BareURL", "ProseStyle/BareURL.yml", BARE_URL)?;
    let count = 3_000;
    let mut source = String::new();
    for at in 0..count {
        write!(
            source,
            indoc! {"
                See https://bare.example/page/{at} and [the docs](https://ok.example/{at}), or <https://auto.example/{at}>.

            "},
            at = at,
        )?;
    }
    let tree = parse(Language::Markdown, &source)?;
    let start = Instant::now();
    let alerts = lint(
        slice::from_ref(&rule),
        &tree,
        &source,
        tree.language.langdex().as_slice(),
    )?;
    eprintln!("{} alerts in {:?}", alerts.len(), start.elapsed());
    assert_eq!(
        alerts.len(),
        2 * count,
        "one alert for each bare URL and autolink, and no failure"
    );
    assert!(
        alerts
            .iter()
            .all(|alert| alert.rule == "ProseStyle.BareURL" && alert.line > 0)
    );
    Ok(())
}
