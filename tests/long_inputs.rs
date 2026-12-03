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
//! rule of `ProseStyle` v0.0.14 (row `HKR-070`).

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

use std::error::Error;
use std::fmt::Write as _;
use std::slice;
use std::time::{Duration, Instant};

use hakkiri::alert::Alert;
use hakkiri::engine::lint;
use hakkiri::rule::Rule;
use hakkiri::{Language, parse};

type TestResult = Result<(), Box<dyn Error>>;

/// The four rules, as a name and a rule file.
const RULES: [(&str, &str); 4] = [
    (
        "Team.Consistency",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: consistency\nmessage: m\neither: {words: terms}\n",
    ),
    (
        "Team.Conditional",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: conditional\nmessage: m\nfirst: '\\bSome\\b'\nsecond: 'application programming interface'\n",
    ),
    (
        "Team.Repetition",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: repetition\nmessage: m\nignorecase: true\nalpha: true\ntokens: ['[^\\s.!?]+']\n",
    ),
    (
        "Team.Readability",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: readability\nmessage: m\nmetrics: [Flesch-Kincaid]\ngrade: -100\n",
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
    // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
    let source = "Some words are here.\nSome terms are the the there.\n".repeat(30_000);
    let alerts = lint_four(&source)?;
    assert_eq!(per_rule(&alerts), [1, 60_000, 30_000, 1]);
    Ok(())
}

/// The `capitalization` and `sequence` rules, as a name and a rule file.
const CASE_RULES: [(&str, &str); 2] = [
    (
        "Team.Capitalization",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: capitalization\nmessage: m\nmatch: $upper\n",
    ),
    (
        "Team.Sequence",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: sequence\nmessage: m\ntokens: [{pattern: the}, {pattern: the}]\n",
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
    // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
    let source = "Some words are here.\nSome terms are the the there.\n".repeat(30_000);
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
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: sequence\nmessage: m\ntokens: [{pattern: go}]\n",
    )];
    let (alerts, took) = lint_rules(&rules, &source)?;
    assert_eq!(count(&alerts, "Team.Sequence"), words);
    assert!(took < Duration::from_secs(20), "took {took:?}");
    Ok(())
}

/// The `spelling` rule, and the `existence` and `substitution` rules that
/// read `affix`, as a name and a rule file.
const SPELLING_RULES: [(&str, &str); 3] = [
    // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
    ("Team.Spelling", "extends: spelling\nmessage: m\n"),
    (
        "Team.Existence",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: existence\nmessage: m\naffix: en_US-web\ntokens: [utilize/DSG]\n",
    ),
    (
        "Team.Substitution",
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "extends: substitution\nmessage: m\naffix: en_US-web\nswap: {approve/DSG: okay}\n",
    ),
];

#[test]
fn spelling_and_affix_over_a_line_of_fifty_thousand_characters() -> TestResult {
    let unit = "We utilize it, then blorft the approved one. ";
    let repeats = 50_000 / unit.len() + 1;
    let source = format!("{}\n", unit.repeat(repeats));
    let (alerts, _) = lint_rules(&SPELLING_RULES, &source)?;
    for (name, _) in SPELLING_RULES {
        assert_eq!(count(&alerts, name), repeats, "{name}");
    }
    Ok(())
}

#[test]
fn spelling_and_affix_over_a_file_of_sixty_thousand_lines() -> TestResult {
    // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
    let source = "We utilize it.\nThen blorft the approved one.\n".repeat(30_000);
    let (alerts, _) = lint_rules(&SPELLING_RULES, &source)?;
    for (name, _) in SPELLING_RULES {
        assert_eq!(count(&alerts, name), 30_000, "{name}");
    }
    Ok(())
}

/// The `BareURL` rule of `ProseStyle` v0.0.16, which reads the address of each
/// link and alt text.
const BARE_URL: &str = "extends: existence\nmessage: \"Bare URL '%s'\"\nlevel: error\nscope:\n  - link\n  - alt\nnonword: true\nraw:\n  - 'https?://[^\\s<>]*[^\\s<>.,;:!?\"'']'\n"; // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))

#[test]
fn a_long_file_with_bare_urls_lints_each_one() -> TestResult {
    let rule = Rule::from_text("ProseStyle.BareURL", "ProseStyle/BareURL.yml", BARE_URL)?;
    let count = 3_000;
    let mut source = String::new();
    for at in 0..count {
        write!(
            source,
            // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
            "See https://bare.example/page/{at} and [the docs](https://ok.example/{at}), or <https://auto.example/{at}>.\n\n"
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
