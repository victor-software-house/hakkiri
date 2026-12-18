//! Split integration tests for `test_command`.

use super::*;

#[test]
fn a_rule_file_with_a_dotted_name_is_named_as_the_style_loader_names_it() -> TestResult {
    let suite = Suite::new("test-dotted");
    let root = suite.scenario("dotted");
    root.file("styles/Team/Foo.v2.yml", HEDGE);
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file(
        "through.test.yml",
        indoc! {"
            - name: through the config
              input: Say perhaps later.
              contains: Team.Foo
              absent: Team.Foo.v2
        "},
    );
    let result = run(root.path(), &["test", "--coverage"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed, 0 uncovered"]);
    Ok(())
}

#[test]
fn a_nested_rule_file_is_named_by_every_folder_under_its_style() -> TestResult {
    let suite = Suite::new("test-nested");
    let root = suite.scenario("nested");
    root.file("styles/Team/Sub/Deep/Bar.yml", HEDGE);
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file(
        "through.test.yml",
        indoc! {"
            - name: through the config
              input: Say perhaps later.
              contains: Team.Sub.Deep.Bar
            - name: alone
              rule: styles/Team/Sub/Deep/Bar.yml
              input: Say perhaps later.
              contains: Team.Sub.Deep.Bar
        "},
    );
    let result = run(root.path(), &["test", "--coverage"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 2 passed, 0 failed, 0 uncovered"]);
    Ok(())
}

#[rstest]
#[case::plain("plain", &["test", "Foo.yml"], "1 file, 1 passed, 0 failed")]
#[case::dot_slash("dot-slash", &["test", "./Foo.yml"], "1 file, 1 passed, 0 failed")]
#[case::coverage_dot("coverage-dot", &["test", "--coverage", "."], "1 file, 1 passed, 0 failed, 0 uncovered")]
#[case::coverage_parent(
    "coverage-parent",
    &["test", "--coverage", "../Team/Foo.yml"],
    "1 file, 1 passed, 0 failed, 0 uncovered"
)]
fn a_rule_file_is_named_from_inside_its_style_folder(
    #[case] name: &str,
    #[case] args: &[&str],
    #[case] count: &str,
) -> TestResult {
    let suite = Suite::new(&format!("test-inside-{name}"));
    let root = suite.scenario("inside");
    root.file("styles/Team/Foo.yml", FOO);
    let folder = root.path().join("styles/Team");
    let result = run(&folder, args, &[])?;
    assert_eq!(result.code, 0, "{args:?}: {}{}", result.out, result.err);
    assert_eq!(result.lines(), [count], "{args:?}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_symlinked_style_folder_is_named_by_its_link() -> TestResult {
    let suite = Suite::new("test-symlink");
    let root = suite.scenario("symlink");
    root.file("shared/TeamStyle/Foo.yml", HEDGE);
    root.file(".config/hakkiri.yaml", CONFIG);
    test_support::mkdir_p(&root.path().join("styles"))?;
    symlink("../shared/TeamStyle", root.path().join("styles/Team"))?;
    root.file(
        "through.test.yml",
        indoc! {"
            - name: through the config
              input: Say perhaps later.
              contains: Team.Foo
              absent: Team.Foo.v2
        "},
    );
    let result = run(
        root.path(),
        &[
            "test",
            "--coverage",
            "through.test.yml",
            "styles/Team/Foo.yml",
        ],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed, 0 uncovered"]);
    Ok(())
}

#[test]
fn a_yaml_rule_file_is_neither_read_nor_covered() -> TestResult {
    let suite = Suite::new("test-yaml-rule");
    let root = styled(&suite, "yaml-rule");
    root.file("styles/Team/Other.yaml", FOO);
    let result = run(root.path(), &["test", "--coverage"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 2 passed, 0 failed, 0 uncovered"]);
    Ok(())
}

#[test]
fn an_explicit_node_modules_folder_is_walked() -> TestResult {
    let suite = Suite::new("test-explicit-modules");
    let root = styled(&suite, "explicit-modules");
    root.file(
        "node_modules/pkg/vendored.test.yml",
        indoc! {"
            - name: vendored
              rule: ../../styles/Team/Filler.yml
              input: A very day.
              contains: Team.Filler
        "},
    );
    root.file(
        "node_modules/pkg/node_modules/deep/inner.test.yml",
        indoc! {"
            - name: inner
              rule: ../../../../styles/Team/Filler.yml
              input: A very day.
              absent: Team.Filler
        "},
    );
    let result = run(root.path(), &["test", "node_modules/pkg"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed"]);
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_rule_path_through_a_symlink_and_back_out_is_read_from_the_folded_path() -> TestResult {
    let suite = Suite::new("test-fold");
    let root = suite.scenario("fold");
    root.file(
        "Team/Foo.yml",
        indoc! {"
            extends: existence
            message: \"Remove '%s'.\"
            level: warning
            tokens: [very]
        "},
    );
    root.file(
        "shared/elsewhere/Team/Foo.yml",
        indoc! {"
            extends: existence
            message: \"Be plain: '%s'.\"
            level: warning
            tokens: [truly]
        "},
    );
    root.file("shared/elsewhere/deeper/.keep", "");
    symlink("shared/elsewhere/deeper", root.path().join("via"))?;
    root.file(
        "fold.test.yml",
        indoc! {"
            - name: through the link and back
              rule: via/../Team/Foo.yml
              input: This is very good.
              want: \"1:9:Team.Foo:Remove 'very'.\"
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed"]);
    Ok(())
}

#[test]
fn an_explicit_node_modules_root_is_walked() -> TestResult {
    let suite = Suite::new("test-modules-root");
    let root = styled(&suite, "modules-root");
    root.file(
        "node_modules/vendored.test.yml",
        indoc! {"
            - name: vendored
              rule: ../styles/Team/Filler.yml
              input: A very day.
              contains: Team.Filler
        "},
    );
    let result = run(root.path(), &["test", "node_modules"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed"]);
    Ok(())
}

#[rstest]
#[case::valid("valid", &["test", "--format", "json"])]
#[case::bogus("bogus", &["test", "--bogus", "--format", "json"])]
fn json_holds_no_escape_byte_under_forced_colour(
    #[case] name: &str,
    #[case] args: &[&str],
) -> TestResult {
    let suite = Suite::new(&format!("test-json-{name}"));
    let root = styled(&suite, "json");
    let output = binary()
        .current_dir(root.path())
        .args(args)
        .env("CLICOLOR_FORCE", "1")
        .env("FORCE_COLOR", "3")
        .env("COLORTERM", "truecolor")
        .output()?;
    assert!(!output.stdout.contains(&0x1b), "{args:?}");
    assert!(!output.stderr.contains(&0x1b), "{args:?}");
    Ok(())
}

#[test]
fn json_reports_test_results_under_forced_colour() -> TestResult {
    let suite = Suite::new("test-json-results");
    let root = styled(&suite, "json");
    let output = binary()
        .current_dir(root.path())
        .args(["test", "--format", "json"])
        .env("CLICOLOR_FORCE", "1")
        .output()?;
    let json: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(json["passed"], 2);
    assert_eq!(json["failed"], 0);
    assert_eq!(json["results"][0]["name"], "flags very");
    assert_eq!(json["uncovered"].as_array().map(Vec::len), Some(0));
    Ok(())
}

#[test]
fn check_loads_the_cases_and_runs_none() -> TestResult {
    let suite = Suite::new("test-check");
    let root = suite.scenario("check");
    root.file(
        "styles/Team/Filler.yml",
        FILLER.replace("want: ''", "want: this-would-fail"),
    );
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_malformed_case_in_a_rule_is_refused_at_load() -> TestResult {
    let suite = Suite::new("test-malformed");
    let root = suite.scenario("malformed");
    root.file(
        "styles/Team/Filler.yml",
        FILLER.replace("    input: It works.", "    inputs: It works."),
    );
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2);
    let root_str = root.path().to_string_lossy();
    insta::assert_snapshot!(
        result.err.replace(root_str.as_ref(), "<ROOT>").trim(),
        @"
    failed <ROOT>/styles/Team/Filler.yml: line 10: unknown field `inputs`, expected one of `name`, `about`, `input`, `format`, `rule`, `want`, `contains`, `absent`
    failed .config/hakkiri.yaml: line 4: styles: `Team` is not a style in any package
    "
    );
    Ok(())
}

#[test]
fn a_style_folder_of_three_rules_covers_every_rule() -> TestResult {
    let result = run(
        &fixture::path(""),
        &["test", "--coverage", "tests/fixtures/cases"],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["3 files, 6 passed, 0 failed, 0 uncovered"]);
    Ok(())
}

#[test]
fn a_name_two_rule_files_share_is_covered_when_either_fires() -> TestResult {
    let suite = Suite::new("test-shared-fires");
    let root = suite.scenario("shared-fires");
    root.file(
        "styles/Team/Terms.yml",
        FOO.replace("Team.Foo", "Team.Terms"),
    );
    root.file("styles/Team/Terms.custom.yml", quiet("simple"));
    let result = run(root.path(), &["test", "--coverage", "styles"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["2 files, 2 passed, 0 failed, 0 uncovered"]);
    Ok(())
}

#[test]
fn a_name_two_rule_files_share_is_reported_once_with_both_files() -> TestResult {
    let suite = Suite::new("test-shared-quiet");
    let root = suite.scenario("shared-quiet");
    root.file("styles/Team/Terms.yml", quiet("zzz"));
    root.file("styles/Team/Terms.custom.yml", quiet("yyy"));
    root.file(
        "styles/Team/Other.yml",
        FOO.replace("Team.Foo", "Team.Other"),
    );
    let result = run(root.path(), &["test", "--coverage", "styles"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "uncovered Team.Terms (named by styles/Team/Terms.custom.yml, styles/Team/Terms.yml): no case makes it flag anything",
            "3 files, 3 passed, 0 failed, 1 uncovered"
        ]
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_project_reached_through_a_link_names_a_nested_rule_as_check_does() -> TestResult {
    let suite = Suite::new("test-link-root");
    let base = suite.scenario("link-root");
    base.file("real/shared/Team/Sub/Bar.yml", HEDGE);
    base.file("real/.config/hakkiri.yaml", CONFIG);
    base.file(
        "real/through.test.yml",
        indoc! {"
            - name: through the config
              input: Say perhaps later.
              contains: Team.Sub.Bar
        "},
    );
    test_support::mkdir_p(&base.path().join("real/styles"))?;
    symlink("../shared/Team", base.path().join("real/styles/Team"))?;
    symlink("real", base.path().join("link"))?;
    let rule = base.path().join("link/styles/Team/Sub/Bar.yml");
    let result = run(
        &base.path().join("real"),
        &[
            "test",
            "--coverage",
            "through.test.yml",
            &rule.to_string_lossy(),
        ],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed, 0 uncovered"]);
    Ok(())
}

#[test]
fn json_lists_an_uncovered_rule_as_an_object_with_files_only_for_a_shared_name() -> TestResult {
    let suite = Suite::new("test-uncovered-json");
    let shared = suite.scenario("shared");
    shared.file("styles/Team/Terms.yml", quiet("zzz"));
    shared.file("styles/Team/Terms.custom.yml", quiet("yyy"));
    shared.file(
        "styles/Team/Other.yml",
        FOO.replace("Team.Foo", "Team.Other"),
    );
    let result = run(
        shared.path(),
        &["test", "--coverage", "--format", "json", "styles"],
        &[],
    )?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    let json: Value = serde_json::from_str(&result.out)?;
    assert_eq!(
        json["uncovered"],
        serde_json::json!([{
            "rule": "Team.Terms",
            "files": ["styles/Team/Terms.custom.yml", "styles/Team/Terms.yml"],
        }])
    );
    let alone = suite.scenario("alone");
    alone.file("styles/Team/Terms.yml", quiet("zzz"));
    alone.file(
        "styles/Team/Other.yml",
        FOO.replace("Team.Foo", "Team.Other"),
    );
    let result = run(
        alone.path(),
        &["test", "--coverage", "--format", "json", "styles"],
        &[],
    )?;
    let json: Value = serde_json::from_str(&result.out)?;
    assert_eq!(
        json["uncovered"],
        serde_json::json!([{"rule": "Team.Terms"}])
    );
    Ok(())
}

/// `ProseStyle` v0.0.14 `NounStack` and `ThingsSpeakNoun` write their messages
/// with `%[1]s` and `%[2]s`, and each rule's own cases look for the filled
/// text.
#[test]
fn the_cases_of_two_rules_with_indexed_verbs_pass() -> TestResult {
    let suite = Suite::new("test-indexed");
    let root = suite.scenario("indexed");
    let fixture = fixture::path("tests/fixtures/sequence-verbs/rules");
    for name in ["NounStack", "ThingsSpeakNoun"] {
        let rule = fs::read_to_string(fixture.join(format!("{name}.yml")))?;
        root.file(format!("styles/ProseStyle/{name}.yml"), &rule);
    }
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["2 files, 6 passed, 0 failed"]);
    Ok(())
}

/// `ProseStyle` v0.0.14 `BareURLInComment` reads the whole Rust file as `raw`.
/// Its own case expects a fence in a doc comment to stay open across a blank
/// line.
#[test]
fn the_cases_of_a_rule_that_reads_a_fence_across_a_blank_line_pass() -> TestResult {
    let suite = Suite::new("test-bare-url-comment");
    let root = suite.scenario("bare-url-comment");
    let rule = fs::read_to_string(fixture::path(
        "tests/fixtures/bare-url-comment/BareURLInComment.yml",
    ))?;
    root.file("styles/ProseStyle/BareURLInComment.yml", &rule);
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 9 passed, 0 failed"]);
    Ok(())
}

#[test]
fn a_case_in_a_format_no_extension_names_reads_as_plain_text() -> TestResult {
    let suite = Suite::new("test-plain");
    let root = suite.scenario("plain");
    root.file("styles/Team/Filler.yml", FILLER_TEXT);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.cfg': {styles: [Team]}
        "},
    );
    root.file(
        "through.test.yml",
        indoc! {"
            - name: through the config
              format: cfg
              input: A very day.
              want: \"1:3:Team.Filler:Remove 'very'.\"
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["2 files, 2 passed, 0 failed"]);
    Ok(())
}

#[test]
fn a_formats_entry_picks_the_reader_of_a_case() -> TestResult {
    let suite = Suite::new("test-formats");
    let root = suite.scenario("formats");
    root.file("styles/Team/Filler.yml", FILLER);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            formats:
              cfg: md
            packages:
              - path: styles
            files:
              '*.cfg': {styles: [Team]}
        "},
    );
    root.file(
        "through.test.yml",
        indoc! {"
            - name: a fence is code
              format: cfg
              input: |
                ```
                very
                ```
              want: ''
        "},
    );
    let result = run(root.path(), &["test", "through.test.yml"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed"]);
    Ok(())
}

#[test]
fn a_case_has_the_extension_of_the_reader_a_formats_entry_picks() -> TestResult {
    let suite = Suite::new("test-formats-extension");
    let root = suite.scenario("extension");
    root.file(
        "styles/Team/Alpha.yml",
        indoc! {"
            extends: existence
            message: \"Found '%s'.\"
            level: warning
            scope: text.md
            tokens: [alpha]
        "},
    );
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            formats:
              cfg: md
            packages:
              - path: styles
            files:
              '*.cfg': {styles: [Team]}
        "},
    );
    root.file(
        "through.test.yml",
        indoc! {"
            - name: text.md reads a mapped case
              format: cfg
              input: An alpha day.
              want: \"1:4:Team.Alpha:Found 'alpha'.\"
        "},
    );
    let result = run(root.path(), &["test", "through.test.yml"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed"]);
    Ok(())
}

#[test]
fn on_unknown_error_stops_a_case_in_a_format_no_reader_reads() -> TestResult {
    let suite = Suite::new("test-on-unknown-error");
    let root = unknown_project(&suite, "error", "error");
    let result = run(root.path(), &["test", "through.test.yml"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.out.contains("no reader reads the format `cfg`"),
        "{}",
        result.out
    );
    Ok(())
}

#[rstest]
#[case::warn("warn")]
#[case::ignore("ignore")]
fn on_unknown_warn_and_ignore_give_a_case_no_alerts(#[case] word: &str) -> TestResult {
    let suite = Suite::new(&format!("test-on-unknown-skip-{word}"));
    let root = unknown_project(&suite, word, word);
    let result = run(root.path(), &["test", "through.test.yml"], &[])?;
    assert_eq!(result.code, 0, "{word}: {}{}", result.out, result.err);
    assert_eq!(result.lines(), ["1 file, 1 passed, 0 failed"], "{word}");
    Ok(())
}

#[test]
fn on_unknown_text_reads_the_case_as_plain_text() -> TestResult {
    let suite = Suite::new("test-on-unknown-text");
    let root = unknown_project(&suite, "text", "text");
    let result = run(root.path(), &["test", "through.test.yml"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert!(
        result.out.contains("failed through.test.yml"),
        "{}",
        result.out
    );
    Ok(())
}
