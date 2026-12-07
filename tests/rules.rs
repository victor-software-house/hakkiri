//! Loading: the rule-loading scenarios of the rule-engine change.
//!
//! Each test loads one rule file and checks the rule it gives, or the error
//! that refuses it.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

use std::error::Error;

use ctl_core::fixture::Suite;
use ctl_core::{formatdoc, indoc};
use hakkiri::rule::{Check, Level, LoadError, Rule, load_style};
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

/// Loads `text` as the file `Team/Rule.yml`.
fn load(text: &str) -> Result<Rule, LoadError> {
    Rule::from_text("Team.Rule", "Team/Rule.yml", text)
}

/// The one problem of a refused rule file.
fn refused(text: &str) -> Result<(String, Option<usize>, String), Box<dyn Error>> {
    let error = load(text).err().ok_or("the rule loaded")?;
    let [problem] = error.problems.as_slice() else {
        return Err(format!("expected one problem: {error}").into());
    };
    assert_eq!(problem.file, "Team/Rule.yml");
    Ok((problem.field.clone(), problem.line, error.to_string()))
}

#[test]
fn a_folder_with_a_rule_and_a_readme() -> TestResult {
    let suite = Suite::new("rules-readme");
    let root = suite.scenario("readme");
    root.file(
        "Team/Filler.yml",
        // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
        "extends: existence\nmessage: \"'%s'\"\ntokens: [very]\n",
    );
    root.file("Team/README.md", "Notes on the style.\n");
    root.file("Team/Other.yaml", "extends: grammar\n");
    let rules = load_style(&root.path().join("Team"))?;
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].name, "Team.Filler");
    Ok(())
}

#[test]
fn every_problem_of_a_folder_is_reported() -> TestResult {
    let suite = Suite::new("rules-problems");
    let root = suite.scenario("problems");
    root.file(
        "Team/A.yml",
        // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
        "extends: existence\ntokens: [a]\n",
    );
    root.file(
        "Team/B.yml",
        // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
        "extends: grammar\nmessage: m\n",
    );
    let error = load_style(&root.path().join("Team"))
        .err()
        .ok_or("the folder loaded")?;
    let files: Vec<_> = error.problems.iter().map(|p| p.file.as_str()).collect();
    assert_eq!(files.len(), 2);
    assert!(files[0].ends_with("A.yml"));
    assert!(files[1].ends_with("B.yml"));
    Ok(())
}

#[test]
fn a_rule_with_no_message() -> TestResult {
    let (_, _, message) = refused(indoc! {"
        extends: existence
        tokens: [very]
    "})?;
    insta::assert_snapshot!(message, @"Team/Rule.yml:2:1: missing field `message`");
    Ok(())
}

#[test]
fn a_rule_with_no_extends() -> TestResult {
    let (_, _, message) = refused("message: m\n")?;
    assert!(message.contains("extends"), "{message}");
    Ok(())
}

#[test]
fn a_check_type_vale_does_not_define() -> TestResult {
    let (field, line, message) = refused(indoc! {"
        extends: grammar
        message: m
    "})?;
    assert_eq!(field, "extends");
    assert_eq!(line, Some(1));
    insta::assert_snapshot!(message, @"Team/Rule.yml:1:10: extends: `grammar` is not a check type: use one of existence, substitution, occurrence, metric, consistency, conditional, repetition, readability, capitalization, sequence, spelling");
    Ok(())
}

#[test]
fn a_script_rule_is_refused() -> TestResult {
    let (field, _, message) = refused(indoc! {"
        extends: script
        message: m
        scope: text
        script: |
          text := import(\"text\")
    "})?;
    assert_eq!(field, "extends");
    assert!(message.contains("script"), "{message}");
    Ok(())
}

#[test]
fn token_in_an_existence_rule() -> TestResult {
    let (_, _, message) = refused(indoc! {"
        extends: existence
        message: m
        token: very
    "})?;
    insta::assert_snapshot!(message, @"Team/Rule.yml:3:1: unknown field `token`, expected one of extends, message, level, scope, link, description, limit, action, matchcase, tests, raw, tokens, affix, exceptions, append, ignorecase, nonword, vocab");
    Ok(())
}

#[test]
fn a_count_that_is_not_a_number() -> TestResult {
    let (field, line, message) = refused(indoc! {"
        extends: occurrence
        message: m
        token: a
        max: many
    "})?;
    assert_eq!(field, "max");
    assert_eq!(line, Some(4));
    assert!(message.contains("many"), "{message}");
    Ok(())
}

#[test]
fn a_number_in_quotes() -> TestResult {
    let rule = load(indoc! {"
        extends: occurrence
        message: m
        token: a
        max: '3'
    "})?;
    let Check::Occurrence(occurrence) = rule.check else {
        return Err("not an occurrence rule".into());
    };
    assert_eq!(occurrence.max, 3);
    Ok(())
}

#[test]
fn a_flag_that_is_not_a_boolean() -> TestResult {
    let (field, line, _) = refused(indoc! {"
        extends: existence
        message: m
        tokens: [a]
        nonword: sometimes
    "})?;
    assert_eq!(field, "nonword");
    assert_eq!(line, Some(4));
    Ok(())
}

#[test]
fn a_rule_with_no_level() -> TestResult {
    let rule = load(indoc! {"
        extends: existence
        message: m
        tokens: [very]
    "})?;
    assert_eq!(rule.level, Level::Warning);
    Ok(())
}

#[test]
fn each_level_loads() -> TestResult {
    for (name, level) in [
        ("suggestion", Level::Suggestion),
        ("warning", Level::Warning),
        ("error", Level::Error),
    ] {
        let rule = load(&format!(
            // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
            "extends: existence\nmessage: m\nlevel: {name}\ntokens: [a]\n"
        ))?;
        assert_eq!(rule.level, level);
    }
    Ok(())
}

#[test]
fn a_level_vale_does_not_define() -> TestResult {
    let (field, line, message) = refused(indoc! {"
        extends: existence
        message: m
        level: info
        tokens: [a]
    "})?;
    assert_eq!(field, "level");
    assert_eq!(line, Some(3));
    assert!(message.contains("Team/Rule.yml"), "{message}");
    Ok(())
}

#[test]
fn an_unclosed_group() -> TestResult {
    let error = load(indoc! {"
        extends: existence
        message: m
        tokens: ['(unclosed']
    "})
    .err()
    .ok_or("the rule loaded")?;
    insta::assert_snapshot!(error.to_string(), @"Team/Rule.yml: tokens: rule `Team.Rule`: the pattern `(unclosed` does not compile: unclosed group");
    Ok(())
}

#[test]
fn a_pattern_that_needs_lookaround_loads() -> TestResult {
    let rule = load(indoc! {r"
        extends: existence
        message: m
        nonword: true
        tokens: ['(?<=a)b']
    "})?;
    let Check::Existence(existence) = rule.check else {
        return Err("not an existence rule".into());
    };
    assert!(existence.pattern.backtracks());
    Ok(())
}

#[test]
fn a_tab_in_the_indentation() -> TestResult {
    // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
    let error = load("extends: existence\nmessage: m\ntokens:\n  - a\n\t- b\n")
        .err()
        .ok_or("the rule loaded")?;
    let [problem] = error.problems.as_slice() else {
        return Err(format!("expected one problem: {error}").into());
    };
    assert_eq!(problem.file, "Team/Rule.yml");
    assert_eq!(problem.line, Some(5), "{error}");
    Ok(())
}

#[test]
fn yes_and_no_stay_strings() -> TestResult {
    let rule = load(indoc! {"
        extends: existence
        message: m
        ignorecase: true
        tokens: [no]
    "})?;
    let Check::Existence(existence) = rule.check else {
        return Err("not an existence rule".into());
    };
    assert!(existence.pattern.source().contains("no"));
    Ok(())
}

#[test]
fn an_action_loads() -> TestResult {
    let rule = load(indoc! {"
        extends: existence
        message: Remove '%s'.
        tokens: [very]
        action:
          name: remove
    "})?;
    let action = rule.action.ok_or("no action")?;
    assert_eq!(action.name, "remove");
    assert_eq!(action.params, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_vocab_flag_loads() -> TestResult {
    load(indoc! {"
        extends: substitution
        message: m
        vocab: false
        swap: {a: b}
    "})?;
    Ok(())
}

#[test]
fn a_rule_with_no_tokens_or_raw_is_refused() -> TestResult {
    let (field, line, message) = refused(indoc! {"
        extends: existence
        message: m
    "})?;
    assert_eq!(field, "");
    assert_eq!(line, Some(1));
    assert!(message.contains("`tokens` and `raw`"), "{message}");
    Ok(())
}

#[test]
fn a_rule_with_only_blank_tokens_is_refused() -> TestResult {
    let (_, line, message) = refused(indoc! {"
        extends: existence
        message: m
        tokens: ['', '  ']
    "})?;
    assert_eq!(line, Some(1));
    assert!(message.contains("`tokens` and `raw`"), "{message}");
    Ok(())
}

#[test]
fn a_metric_with_only_blank_tokens_is_refused() -> TestResult {
    let (_, line, message) = refused(indoc! {"
        extends: metric
        message: m
        tokens: ['  ']
        formula: occurrences
        condition: '> 3'
    "})?;
    assert_eq!(line, Some(1));
    assert!(message.contains("`tokens` and `raw`"), "{message}");
    Ok(())
}

#[test]
fn a_metric_with_an_empty_raw_is_refused() -> TestResult {
    let (_, line, message) = refused(indoc! {"
        extends: metric
        message: m
        raw: ['']
        formula: occurrences
        condition: '> 3'
    "})?;
    assert_eq!(line, Some(1));
    assert!(message.contains("`tokens` and `raw`"), "{message}");
    Ok(())
}

#[test]
fn a_rule_with_only_raw_loads() -> TestResult {
    load(indoc! {r"
        extends: existence
        message: m
        raw: ['\bvery\b']
    "})?;
    Ok(())
}

#[test]
fn a_doc_scope_is_refused() -> TestResult {
    let (field, _, message) = refused(indoc! {"
        extends: existence
        message: m
        scope: doc(heading)
        tokens: [a]
    "})?;
    assert_eq!(field, "scope");
    assert!(message.contains("doc("), "{message}");
    Ok(())
}

#[test]
fn a_swap_loads_longest_key_first() -> TestResult {
    let rule = load(indoc! {"
        extends: substitution
        message: m
        swap:
          order: sequence
          in order to: to
    "})?;
    let Check::Substitution(substitution) = rule.check else {
        return Err("not a substitution rule".into());
    };
    let keys: Vec<_> = substitution
        .swaps
        .iter()
        .map(|swap| swap.key.as_str())
        .collect();
    assert_eq!(keys, ["in order to", "order"]);
    Ok(())
}

#[test]
fn a_metric_counts_tokens() -> TestResult {
    let rule = load(indoc! {"
        extends: metric
        message: m
        nonword: true
        tokens: [';']
        formula: occurrences / words
        condition: '> 3'
    "})?;
    let Check::Metric(metric) = rule.check else {
        return Err("not a metric rule".into());
    };
    assert!(metric.tokens.is_some());
    Ok(())
}

#[test]
fn a_scope_hakkiri_does_not_define() -> TestResult {
    let error = load(indoc! {"
        extends: existence
        message: m
        scope: chapter
        tokens: [a]
    "})
    .err()
    .ok_or("the rule loaded")?;
    insta::assert_snapshot!(error.to_string(), @"Team/Rule.yml: scope: rule `Team.Rule`: `chapter` is not a scope hakkiri defines");
    Ok(())
}

#[rstest]
#[case::bool_message("true", "[a]", "true")]
#[case::neg_int_message("-3", "[a]", "-3")]
#[case::pos_int_message("42", "[a]", "42")]
#[case::float_message("1.5", "[a]", "1.5")]
#[case::bool_tokens("m", "true", "m")]
#[case::neg_int_tokens("m", "-3", "m")]
#[case::pos_int_tokens("m", "42", "m")]
#[case::float_tokens("m", "1.5", "m")]
fn scalar_values_coerce_into_text_and_texts_fields(
    #[case] message: &str,
    #[case] tokens: &str,
    #[case] expected_message: &str,
) -> TestResult {
    let source = formatdoc! {"
        extends: existence
        message: {message}
        tokens: {tokens}
    "};
    let rule = load(&source)?;
    assert_eq!(rule.message, expected_message);
    Ok(())
}

#[rstest]
#[case::readability_int("8")]
#[case::readability_neg("-1")]
#[case::readability_float("8.5")]
fn numeric_scalars_load_in_number_fields(#[case] grade: &str) -> TestResult {
    let source = formatdoc! {"
        extends: readability
        message: m
        metrics: [SMOG]
        grade: {grade}
    "};
    let rule = load(&source)?;
    assert_eq!(rule.name, "Team.Rule");
    Ok(())
}

#[rstest]
#[case::count_bool("occurrence", "token: a", "min", "true")]
#[case::count_float("occurrence", "token: a", "min", "1.5")]
#[case::count_neg("occurrence", "token: a", "min", "-1")]
#[case::number_bool("readability", "metrics: [SMOG]", "grade", "true")]
#[case::flag_pos("existence", "tokens: [a]", "ignorecase", "1")]
#[case::flag_neg("existence", "tokens: [a]", "ignorecase", "-1")]
#[case::flag_float("existence", "tokens: [a]", "ignorecase", "1.5")]
#[case::pairs_bool("substitution", "scope: text", "swap", "true")]
#[case::pairs_pos("substitution", "scope: text", "swap", "1")]
#[case::pairs_neg("substitution", "scope: text", "swap", "-1")]
#[case::pairs_float("substitution", "scope: text", "swap", "1.5")]
fn non_matching_scalar_types_are_refused(
    #[case] extends: &str,
    #[case] extra: &str,
    #[case] field: &str,
    #[case] value: &str,
) -> TestResult {
    let source = formatdoc! {"
        extends: {extends}
        message: m
        {extra}
        {field}: {value}
    "};
    let (actual_field, _, _) = refused(&source)?;
    assert_eq!(actual_field, field);
    Ok(())
}
