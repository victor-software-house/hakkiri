//! `hakkiri check` with a rule setting that names one rule: the scenarios of
//! the rule-setting change.
//!
//! Each test writes a project in a temporary directory, runs the binary in it,
//! and reads the exit status and the output.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

#[path = "common/indent.rs"]
mod indent;

use std::error::Error;

use ctl_core::{formatdoc, indoc};

mod common;

use common::run;
use ctl_core::fixture::{Root, Suite};
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

/// A text that each rule below flags once: `very`, `terrible`, `maybe` and
/// `bland` start at columns 9, 14, 23 and 29.
const TEXT: &str = "This is very terrible maybe bland.\n";

/// A text only `very` flags.
const VERY: &str = "This is very good.\n";

/// A rule that warns on `very`.
const FILLER: &str = indoc! {"
        extends: existence
        message: \"Remove '%s'.\"
        level: warning
        tokens: [very]
    "};

/// A second rule file for `very`, with another message.
const FILLER_CUSTOM: &str = indoc! {"
        extends: existence
        message: \"Custom '%s'.\"
        level: warning
        tokens: [very]
    "};

/// A rule that fails on `terrible`.
const HARSH: &str = indoc! {"
        extends: existence
        message: \"Never '%s'.\"
        level: error
        tokens: [terrible]
    "};

/// A rule that only suggests against `maybe`.
const HINT: &str = indoc! {"
        extends: existence
        message: \"Say '%s' less.\"
        level: suggestion
        tokens: [maybe]
    "};

/// A rule of the style `Other` that warns on `bland`.
const BLAND: &str = indoc! {"
        extends: existence
        message: \"Plain '%s'.\"
        level: warning
        tokens: [bland]
    "};

/// A project with the styles `Team` and `Other`, the config `files` and the
/// files `a.md` and `b.md`, both containing [`TEXT`].
fn project<'a>(suite: &'a Suite, name: &str, files: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Team/Filler.yml", FILLER);
    root.file("styles/Team/Harsh.yml", HARSH);
    root.file("styles/Team/Hint.yml", HINT);
    root.file("styles/Other/Bland.yml", BLAND);
    root.file(
        ".config/hakkiri.yaml",
        formatdoc!(
            "
            packages:
              - path: styles
            files:
            {files}"
        ),
    );
    root.file("a.md", TEXT);
    root.file("b.md", TEXT);
    root
}

#[test]
fn a_rule_of_a_style_no_glob_lists_runs_at_the_level_the_glob_sets() -> TestResult {
    let suite = Suite::new("rule-setting-unlisted");
    let root = project(
        &suite,
        "unlisted",
        "  'a.md': {styles: [Other], Team.Filler: warning}\n",
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "a.md:1:29: warning Other.Bland: Plain 'bland'.",
            "2 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_rule_setting_with_no_styles_runs_that_rule_alone_at_its_level() -> TestResult {
    let suite = Suite::new("rule-setting-alone");
    let root = project(&suite, "alone", "  'a.md': {Team.Hint: error}\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:23: error Team.Hint: Say 'maybe' less.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn off_on_a_rule_of_a_style_no_glob_lists_changes_nothing() -> TestResult {
    let suite = Suite::new("rule-setting-off-unlisted");
    let root = project(
        &suite,
        "off-unlisted",
        "  'a.md': {styles: [Other], Team.Filler: off}\n",
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:29: warning Other.Bland: Plain 'bland'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_style_one_glob_lists_and_another_glob_enables_by_rule() -> TestResult {
    let suite = Suite::new("rule-setting-two-globs");
    let root = project(
        &suite,
        "two-globs",
        &indent::two(indoc! {"
            '*.md': {styles: [Other]}
            'a.md': {Team.Harsh: error}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:14: error Team.Harsh: Never 'terrible'.",
            "a.md:1:29: warning Other.Bland: Plain 'bland'.",
            "b.md:1:29: warning Other.Bland: Plain 'bland'.",
            "3 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_later_glob_turns_a_rule_on_after_an_earlier_one_turned_it_off() -> TestResult {
    let suite = Suite::new("rule-setting-on-after-off");
    let root = project(
        &suite,
        "on-after-off",
        &indent::two(indoc! {"
            '*.md': {styles: [Team], Team.Harsh: off}
            'a.md': {Team.Harsh: error}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "a.md:1:14: error Team.Harsh: Never 'terrible'.",
            "a.md:1:23: suggestion Team.Hint: Say 'maybe' less.",
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "b.md:1:23: suggestion Team.Hint: Say 'maybe' less.",
            "5 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_later_glob_turns_a_rule_off_after_an_earlier_one_enabled_it() -> TestResult {
    let suite = Suite::new("rule-setting-off-after-on");
    let root = project(
        &suite,
        "off-after-on",
        &indent::two(indoc! {"
            '*.md': {Team.Filler: warning}
            'a.md': {Team.Filler: off}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_later_glob_sets_the_level_again() -> TestResult {
    let suite = Suite::new("rule-setting-level-again");
    let root = project(
        &suite,
        "level-again",
        &indent::two(indoc! {"
            '*.md': {Team.Filler: warning}
            'a.md': {Team.Filler: error}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: error Team.Filler: Remove 'very'.",
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "2 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_later_list_of_styles_keeps_the_rule_an_earlier_glob_enabled() -> TestResult {
    let suite = Suite::new("rule-setting-list-keeps");
    let root = project(
        &suite,
        "list-keeps",
        &indent::two(indoc! {"
            '*.md': {Team.Filler: warning}
            'a.md': {styles: [Other]}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "a.md:1:29: warning Other.Bland: Plain 'bland'.",
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "3 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn an_empty_list_of_styles_drops_every_rule_a_glob_of_lower_rank_enabled() -> TestResult {
    let suite = Suite::new("rule-setting-empty-list");
    let root = project(
        &suite,
        "empty-list",
        &indent::two(indoc! {"
            '*.md': {styles: [Other], Team.Filler: warning}
            'a.md': {styles: []}
            'b.md': {styles: [], Team.Hint: warning}
        "}),
    );
    root.file("c.md", TEXT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "b.md:1:23: warning Team.Hint: Say 'maybe' less.",
            "c.md:1:9: warning Team.Filler: Remove 'very'.",
            "c.md:1:29: warning Other.Bland: Plain 'bland'.",
            "3 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn the_order_of_keys_inside_a_glob_does_not_matter() -> TestResult {
    let suite = Suite::new("rule-setting-key-order");
    let root = project(
        &suite,
        "key-order",
        "  'a.md': {Team.Harsh: off, styles: [Team]}\n",
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "a.md:1:23: suggestion Team.Hint: Say 'maybe' less.",
            "2 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_name_clash_in_a_style_enabled_only_by_rule_is_not_refused() -> TestResult {
    let suite = Suite::new("rule-setting-clash");
    let root = suite.scenario("clash");
    root.file("styles/Team/Terms.yml", FILLER);
    root.file("styles/Team/Terms.custom.yml", FILLER_CUSTOM);
    root.file("styles/Other/Bland.yml", BLAND);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Other], Team.Terms: warning}
        "},
    );
    root.file("a.md", VERY);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Terms: Remove 'very'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn on_runs_a_rule_of_a_style_no_glob_lists_at_the_level_of_its_rule_file() -> TestResult {
    let suite = Suite::new("rule-setting-on");
    let root = project(
        &suite,
        "on",
        &indent::two(indoc! {"
            'a.md':
              styles: [Other]
              Team.Hint: on
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:23: suggestion Team.Hint: Say 'maybe' less.",
            "a.md:1:29: warning Other.Bland: Plain 'bland'.",
            "2 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn on_turns_a_rule_back_on_after_off_at_the_level_of_its_rule_file() -> TestResult {
    let suite = Suite::new("rule-setting-on-after-off-own");
    let root = project(
        &suite,
        "on-after-off-own",
        &indent::two(indoc! {"
            '*.md': {styles: [Team], Team.Harsh: off}
            'a.md': {Team.Harsh: on}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "a.md:1:14: error Team.Harsh: Never 'terrible'.",
            "a.md:1:23: suggestion Team.Hint: Say 'maybe' less.",
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "b.md:1:23: suggestion Team.Hint: Say 'maybe' less.",
            "5 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_folder_beats_a_file_type() -> TestResult {
    let suite = Suite::new("rule-setting-folder");
    let root = project(
        &suite,
        "folder",
        &indent::two(indoc! {"
            'docs/*': {Team.Filler: error}
            '*.mdx': {Team.Filler: warning}
        "}),
    );
    root.file("a.mdx", VERY);
    root.file("docs/a.mdx", VERY);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.mdx:1:9: warning Team.Filler: Remove 'very'.",
            "docs/a.mdx:1:9: error Team.Filler: Remove 'very'.",
            "2 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_deeper_glob_beats_a_shallower_one_written_after_it() -> TestResult {
    let suite = Suite::new("rule-setting-deeper");
    let root = project(
        &suite,
        "deeper",
        &indent::two(indoc! {"
            'docs/**/*.md': {Team.Filler: error}
            '*.md': {Team.Filler: warning}
        "}),
    );
    root.file("docs/api/x.md", VERY);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "docs/api/x.md:1:9: error Team.Filler: Remove 'very'.",
            "3 alerts in 3 files"
        ]
    );
    Ok(())
}

#[test]
fn a_glob_with_more_literal_characters_wins() -> TestResult {
    let suite = Suite::new("rule-setting-literal");
    let root = project(
        &suite,
        "literal",
        &indent::two(indoc! {"
            'a*.md': {Team.Filler: error}
            '*.md': {Team.Filler: warning}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: error Team.Filler: Remove 'very'.",
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "2 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_glob_with_alternatives_ranks_as_its_most_specific_alternative_that_matches() -> TestResult {
    let suite = Suite::new("rule-setting-alternatives");
    let root = project(
        &suite,
        "alternatives",
        &indent::two(indoc! {"
            '{*.md,docs/a.md}': {Team.Filler: error}
            'docs/*.md': {Team.Filler: warning}
        "}),
    );
    root.file("docs/a.md", VERY);
    root.file("docs/b.md", VERY);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: error Team.Filler: Remove 'very'.",
            "b.md:1:9: error Team.Filler: Remove 'very'.",
            "docs/a.md:1:9: error Team.Filler: Remove 'very'.",
            "docs/b.md:1:9: warning Team.Filler: Remove 'very'.",
            "4 alerts in 4 files"
        ]
    );
    Ok(())
}

#[test]
fn a_more_specific_off_written_first_still_wins() -> TestResult {
    let suite = Suite::new("rule-setting-off-first");
    let root = project(
        &suite,
        "off-first",
        &indent::two(indoc! {"
            'a.md': {Team.Filler: off}
            '*.md': {Team.Filler: warning}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "b.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_level_stays_when_globs_of_higher_rank_turn_the_rule_off_and_on() -> TestResult {
    let suite = Suite::new("rule-setting-level-stays");
    let root = project(
        &suite,
        "level-stays",
        &indent::two(indoc! {"
            '*.md': {Team.Hint: error}
            'a?md': {Team.Hint: off}
            'a.md': {Team.Hint: on}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:23: error Team.Hint: Say 'maybe' less.",
            "b.md:1:23: error Team.Hint: Say 'maybe' less.",
            "2 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_word_that_is_no_level_is_refused_with_its_line() -> TestResult {
    let suite = Suite::new("rule-setting-no-level");
    let root = project(
        &suite,
        "no-level",
        &indent::two(indoc! {"
            'a.md':
              styles: [Other]
              Team.Hint: yes
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.err.contains(
            "line 6: Team.Hint: `yes` is not a level: use suggestion, warning or error, `on` or `off`"
        ),
        "{}",
        result.err
    );
    Ok(())
}

/// The three faults below sit under glob keys that contain `.`, `*`, `/`, `[`
/// and `{`, and one setting key that contains a `.`.
/// Each is written as one key of the config.
#[rstest]
#[case::glob_hint("glob-hint", "line 4: Team.Hint: `yes` is not a level")]
#[case::sub_hint("sub-hint", "line 7: Team.Hint: `maybe` is not a level")]
#[case::styles("styles", "line 8: styles: `Nope` is not a style in any package")]
fn a_fault_under_a_glob_key_with_dots_stars_and_slashes_lands_on_its_own_line(
    #[case] name: &str,
    #[case] expected: &str,
) -> TestResult {
    let suite = Suite::new(&format!("rule-setting-glob-lines-{name}"));
    let root = project(
        &suite,
        "glob-lines",
        &indent::two(indoc! {"
            'docs/**/*.md': {Team.Hint: yes}
            'src/{a,b}/lib.rs':
              styles: [Other]
              Team.Hint: maybe
            'x[1].md': {styles: [Nope]}
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(result.err.contains(expected), "{expected}: {}", result.err);
    Ok(())
}

#[rstest]
#[case::hint("hint", "line 4: Team.Hint: `yes` is not a level")]
#[case::styles("styles", "line 4: styles: `Nope` is not a style in any package")]
fn a_fault_in_a_glob_written_in_flow_style_still_names_its_line(
    #[case] name: &str,
    #[case] expected: &str,
) -> TestResult {
    let suite = Suite::new(&format!("rule-setting-flow-lines-{name}"));
    let root = project(
        &suite,
        "flow-lines",
        "  {'docs/**/*.md': {Team.Hint: yes}, 'a.md': {styles: [Nope]}}\n",
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(result.err.contains(expected), "{expected}: {}", result.err);
    Ok(())
}

#[test]
fn a_fault_about_a_later_style_names_the_line_of_that_style() -> TestResult {
    let suite = Suite::new("rule-setting-later-style");
    let root = project(
        &suite,
        "later-style",
        &indent::two(indoc! {"
            'a.md':
              styles:
                - Other
                - Nope
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("line 7: styles: `Nope` is not a style in any package"),
        "{}",
        result.err
    );
    Ok(())
}

/// A glob that is no glob, and a setting for a rule that does not exist, each
/// with a block value.
/// The fault is about the key, so it points to the key's line and not the line
/// below it.
#[rstest]
#[case::bad_glob("bad-glob", "line 4: [a: is not a glob")]
#[case::unknown_rule(
    "unknown-rule",
    "line 7: Nope.Rule: is neither `styles` nor a rule in any style the config loads"
)]
fn a_fault_about_a_key_with_a_block_value_names_the_line_of_the_key(
    #[case] name: &str,
    #[case] expected: &str,
) -> TestResult {
    let suite = Suite::new(&format!("rule-setting-key-lines-{name}"));
    let root = project(
        &suite,
        "key-lines",
        &indent::two(indoc! {"
            '[a':
              styles: [Other]
            'a.md':
              Nope.Rule:
                - x
        "}),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(result.err.contains(expected), "{expected}: {}", result.err);
    Ok(())
}
