//! `hakkiri test`: the scenarios of the test-command change.
//!
//! Each test writes a style folder and its cases in a temporary directory.
//! It runs the binary there and reads the exit status and the two streams.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

#[path = "test_command/cases.rs"]
mod cases;

mod common;
#[path = "common/fixture.rs"]
mod fixture;
mod test_support;

use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;

use common::{binary, run};
use ctl_core::fixture::{Root, Suite};
use ctl_core::{formatdoc, indoc};
use rstest::rstest;
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

/// A rule that warns on `very`, with two cases.
const FILLER: &str = indoc! {"
    extends: existence
    message: \"Remove '%s'.\"
    level: warning
    tokens: [very]
    tests:
      - name: flags very
        input: This is very good.
        want: \"1:9:Team.Filler:Remove 'very'.\"
      - name: a clean line
        input: It works.
        want: ''
"};

/// A rule that warns on `perhaps`, with no case.
const HEDGE: &str = indoc! {"
        extends: existence
        message: \"Be direct: '%s'.\"
        level: warning
        tokens: [perhaps]
    "};

/// A project config with `*.md` under the style `Team`.
const CONFIG: &str = indoc! {"
    packages:
      - path: styles
    files:
      '*.md': {styles: [Team]}
"};

/// A project config that turns `Team.Filler` off for `*.md`.
const CONFIG_OFF: &str = indoc! {"
        packages:
          - path: styles
        files:
          '*.md': {styles: [Team], Team.Filler: off}
    "};

/// A project config that hides the text between `BEGIN` and `END` from `*.md`.
const CONFIG_IGNORING: &str = indoc! {"
    packages:
      - path: styles
    files:
      '*.md':
        styles: [Team]
        block_ignores:
          - \"(?s)BEGIN(.*?)END\"
"};

/// A project whose style `Team` has a rule with two cases.
fn styled<'a>(suite: &'a Suite, name: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Team/Filler.yml", FILLER);
    root
}

/// A case input whose front matter no parser reads.
const BROKEN_INPUT: &str = "\"---\\ntitle: [open\\n---\\n\\nA very day.\\n\"";

/// A rule on `very` that has one case, so it takes the name of its own file.
const FOO: &str = indoc! {"
    extends: existence
    message: \"Remove '%s'.\"
    level: warning
    tokens: [very]
    tests:
      - name: flags very
        input: This is very good.
        want: \"1:9:Team.Foo:Remove 'very'.\"
"};

/// A rule on `token` whose one case expects no `Team.Terms` alert, so it
/// passes and never fires.
fn quiet(token: &str) -> String {
    formatdoc!(
        "
            extends: existence
            message: \"Remove '%s'.\"
            level: warning
            tokens: [{token}]
            tests:
              - name: quiet
                input: This is good.
                absent: Team.Terms
        "
    )
}

/// A rule that warns on `very`, with a case in plain text.
const FILLER_TEXT: &str = indoc! {"
    extends: existence
    message: \"Remove '%s'.\"
    level: warning
    tokens: [very]
    tests:
      - name: flags very in plain text
        format: cfg
        input: This is very good.
        want: \"1:9:Team.Filler:Remove 'very'.\"
"};

/// A project that runs `Team` on `*.cfg` and sets `on_unknown`.
fn unknown_project<'a>(suite: &'a Suite, name: &str, word: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Team/Filler.yml", FILLER);
    root.file(
        ".config/hakkiri.yaml",
        formatdoc!(
            "
                on_unknown: {word}
                packages:
                  - path: styles
                files:
                  '*.cfg': {{styles: [Team]}}
            "
        ),
    );
    root.file(
        "through.test.yml",
        indoc! {"
            - name: a very day
              format: cfg
              input: A very day.
              want: ''
        "},
    );
    root
}

#[test]
fn a_rule_and_a_test_file_run_five_cases() -> TestResult {
    let suite = Suite::new("test-five");
    let root = styled(&suite, "five");
    root.file(
        "test/package.test.yml",
        indoc! {"
            - name: one
              rule: ../styles/Team/Filler.yml
              input: A very good day.
              contains: Team.Filler
            - name: two
              rule: ../styles/Team/Filler.yml
              input: A good day.
              absent: Team.Filler
            - name: three
              rule: ../styles/Team/Filler.yml
              input: A good day.
              want: ''
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["2 files, 5 passed, 0 failed"]);
    Ok(())
}

#[test]
fn yaml_that_is_not_a_rule_is_not_read() -> TestResult {
    let suite = Suite::new("test-foreign");
    let root = styled(&suite, "foreign");
    root.file(
        ".github/ci.yml",
        indoc! {"
        name: ci
        on: push
    "},
    );
    root.file(
        "ci.yml",
        indoc! {"
        name: ci
        on: push
    "},
    );
    root.file(
        "eslint.yml",
        indoc! {"
        extends: standard
        rules: {}
    "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 2 passed, 0 failed"]);
    Ok(())
}

#[test]
fn no_case_is_an_error() -> TestResult {
    let suite = Suite::new("test-none");
    let root = suite.scenario("none");
    root.file("styles/Team/Hedge.yml", HEDGE);
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 2);
    assert!(result.out.contains("no case found"), "{}", result.out);
    Ok(())
}

#[test]
fn a_case_that_asserts_nothing_does_not_run() -> TestResult {
    let suite = Suite::new("test-nothing");
    let root = styled(&suite, "nothing");
    root.file(
        "bad.test.yml",
        indoc! {"
            - name: nothing
              rule: styles/Team/Filler.yml
              input: A very day.
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 2);
    assert!(
        result
            .out
            .contains("needs one of `want`, `contains` or `absent`"),
        "{}",
        result.out
    );
    assert_eq!(result.lines().last(), Some(&"1 file, 2 passed, 0 failed"));
    Ok(())
}

#[test]
fn a_duplicate_name_and_an_unknown_field_are_refused() -> TestResult {
    let suite = Suite::new("test-refused");
    let root = styled(&suite, "refused");
    root.file(
        "twice.test.yml",
        indoc! {"
            - {name: same, rule: styles/Team/Filler.yml, want: ''}
            - {name: same, rule: styles/Team/Filler.yml, want: ''}
        "},
    );
    root.file(
        "view.test.yml",
        indoc! {"
            - name: view
              view: Titles
              rule: styles/Team/Filler.yml
              want: ''
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 2);
    insta::assert_snapshot!(result.out.trim(), @"
    failed twice.test.yml: twice.test.yml:1:3: [0]: the name `same` is used by two cases: give each case its own name
    failed view.test.yml: view.test.yml:2:3: unknown field `view`, expected one of `name`, `about`, `input`, `format`, `rule`, `want`, `contains`, `absent`
    1 file, 2 passed, 0 failed
    ");
    Ok(())
}

#[test]
fn a_failed_case_prints_its_file_name_and_reason() -> TestResult {
    let suite = Suite::new("test-failed");
    let root = suite.scenario("failed");
    root.file(
        "styles/Team/Filler.yml",
        FILLER.replace(
            "tests:",
            indoc! {"
        tests:
          - name: flags filler
            about: Issue 7.
            input: It works.
            contains: Team.Filler"},
        ),
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "failed styles/Team/Filler.yml: flags filler",
            "  output does not contain \"Team.Filler\"",
            "  about: Issue 7.",
            "  got: no alerts",
            "1 file, 2 passed, 1 failed",
        ]
    );
    Ok(())
}

#[test]
fn a_want_that_differs_prints_a_diff() -> TestResult {
    let suite = Suite::new("test-diff");
    let root = suite.scenario("diff");
    root.file("styles/Team/Filler.yml", FILLER.replace("1:9:", "1:8:"));
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 1);
    assert_eq!(
        result.lines(),
        [
            "failed styles/Team/Filler.yml: flags very",
            "  output does not match",
            "  - 1:8:Team.Filler:Remove 'very'.",
            "  + 1:9:Team.Filler:Remove 'very'.",
            "1 file, 1 passed, 1 failed",
        ]
    );
    Ok(())
}

#[test]
fn a_case_that_cannot_run_is_reported_with_the_others() -> TestResult {
    let suite = Suite::new("test-cannot");
    let root = styled(&suite, "cannot");
    root.file(
        "mixed.test.yml",
        indoc! {"
            - name: gone
              rule: Missing.yml
              input: A very day.
              contains: Team.Filler
            - name: fails
              rule: styles/Team/Filler.yml
              input: A day.
              contains: Team.Filler
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 2);
    insta::assert_snapshot!(result.out.trim(), @r#"
    could not run mixed.test.yml: gone: Missing.yml: No such file or directory (os error 2)
    failed mixed.test.yml: fails
      output does not contain "Team.Filler"
      got: no alerts
    2 files, 2 passed, 2 failed
    "#);
    Ok(())
}

#[test]
fn an_isolated_case_ignores_the_config_and_another_follows_it() -> TestResult {
    let suite = Suite::new("test-config");
    let root = styled(&suite, "config");
    root.file(".config/hakkiri.yaml", CONFIG_OFF);
    root.file(
        "through.test.yml",
        indoc! {"
            - name: through the config
              input: A very day.
              contains: Team.Filler
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert!(
        result
            .out
            .contains("failed through.test.yml: through the config"),
        "{}",
        result.out
    );
    assert_eq!(result.lines().last(), Some(&"2 files, 2 passed, 1 failed"));
    Ok(())
}

#[test]
fn a_case_through_the_config_lints_with_its_styles() -> TestResult {
    let suite = Suite::new("test-through");
    let root = styled(&suite, "through");
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file(
        "through.test.yml",
        indoc! {"
            - name: through the config
              input: A very day.
              contains: Team.Filler
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["2 files, 3 passed, 0 failed"]);
    Ok(())
}

#[test]
fn a_case_through_the_config_discovers_ancestor_from_subdir() -> TestResult {
    let suite = Suite::new("test-through-upward");
    let root = styled(&suite, "upward");
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file(
        "nested/sub/through.test.yml",
        indoc! {"
            - name: through ancestor config
              input: A very day.
              contains: Team.Filler
        "},
    );
    let result = run(&root.path().join("nested/sub"), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed"]);
    Ok(())
}

#[test]
fn a_case_whose_front_matter_no_parser_reads_cannot_run() -> TestResult {
    let suite = Suite::new("test-front-matter");
    let root = styled(&suite, "front-matter");
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file(
        "styles/Team/Embedded.yml",
        formatdoc!(
            "
                extends: existence
                message: \"Remove '%s'.\"
                level: warning
                tokens: [very]
                tests:
                  - name: in a rule
                    input: {BROKEN_INPUT}
                    want: ''
            "
        ),
    );
    root.file(
        "broken.test.yml",
        formatdoc!(
            "
                - name: through the config
                  input: {BROKEN_INPUT}
                  contains: Team.Filler
                - name: by rule key
                  rule: styles/Team/Filler.yml
                  input: {BROKEN_INPUT}
                  contains: Team.Filler
            "
        ),
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.out.contains("in a rule: front matter: line 2: "),
        "in a rule: {}",
        result.out
    );
    Ok(())
}

#[rstest]
#[case::through_config("through the config")]
#[case::by_rule_key("by rule key")]
fn a_case_with_broken_front_matter_is_reported_per_case(#[case] name: &str) -> TestResult {
    let suite = Suite::new(&format!("test-broken-fm-{}", name.replace(' ', "-")));
    let root = styled(&suite, "broken-fm");
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file(
        "broken.test.yml",
        formatdoc!(
            "
                - name: through the config
                  input: {BROKEN_INPUT}
                  contains: Team.Filler
                - name: by rule key
                  rule: styles/Team/Filler.yml
                  input: {BROKEN_INPUT}
                  contains: Team.Filler
            "
        ),
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .out
            .contains(&format!("{name}: front matter: line 2: ")),
        "{name}: {}",
        result.out
    );
    Ok(())
}

#[test]
fn a_case_through_the_config_reads_the_text_the_config_ignores() -> TestResult {
    let suite = Suite::new("test-ignoring");
    let root = styled(&suite, "ignoring");
    root.file(".config/hakkiri.yaml", CONFIG_IGNORING);
    root.file(
        "through.test.yml",
        indoc! {"
            - name: an ignored block
              input: \"BEGIN\\nA very day.\\nEND\\n\"
              want: ''
        "},
    );
    root.file(
        "doc.md",
        indoc! {"
        BEGIN
        A very day.
        END
    "},
    );
    let checked = run(root.path(), &["check", "doc.md"], &[])?;
    assert_eq!(checked.code, 0, "{}{}", checked.out, checked.err);
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["2 files, 3 passed, 0 failed"]);
    Ok(())
}

#[test]
fn coverage_names_a_rule_no_case_fires() -> TestResult {
    let suite = Suite::new("test-coverage");
    let root = styled(&suite, "coverage");
    root.file(
        "styles/Team/Hedge.yml",
        formatdoc!(
            "
            {HEDGE}tests:
              - name: nothing flagged
                input: Perhaps.
                want: ''
        "
        ),
    );
    let plain = run(root.path(), &["test"], &[])?;
    assert_eq!(plain.code, 0, "{}{}", plain.out, plain.err);
    let covered = run(root.path(), &["test", "--coverage"], &[])?;
    assert_eq!(covered.code, 1, "{}{}", covered.out, covered.err);
    assert_eq!(
        covered.lines(),
        [
            "uncovered Team.Hedge: no case makes it flag anything",
            "2 files, 3 passed, 0 failed, 1 uncovered",
        ]
    );
    Ok(())
}

#[test]
fn a_walk_skips_node_modules() -> TestResult {
    let suite = Suite::new("test-node-modules");
    let root = styled(&suite, "node-modules");
    root.file(
        "node_modules/pkg/vendored.test.yml",
        indoc! {"
            - name: vendored
              rule: ../../styles/Team/Filler.yml
              input: A very day.
              absent: Team.Filler
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 2 passed, 0 failed"]);
    Ok(())
}
