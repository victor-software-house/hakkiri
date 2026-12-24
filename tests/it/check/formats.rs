//! Split integration tests for `check`.

use rstest::rstest;

use super::*;

#[test]
fn formats_override_the_extension_that_names_a_reader() -> TestResult {
    let suite = Suite::new("check-formats-override");
    let root = project(&suite, "override", &with_formats("  md: text\n"));
    root.file(
        "a.md",
        indoc! {"
        ```
        very
        ```
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "a.md:2:1: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn formats_map_a_file_name_and_a_glob() -> TestResult {
    let suite = Suite::new("check-formats-names");
    let root = project(
        &suite,
        "names",
        &with_formats(&indent::two(indoc! {"
            NOTES: md
            'conf/*.cfg': md
        "})),
    );
    root.file(
        "NOTES",
        indoc! {"
        ```
        very
        ```
    "},
    );
    root.file(
        "conf/x.cfg",
        indoc! {"
        ```
        very
        ```
    "},
    );
    root.file(
        "other.cfg",
        indoc! {"
        ```
        very
        ```
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "other.cfg:2:1: warning Team.Filler: Remove 'very'.",
            "1 alert in 3 files",
        ],
        "the name and the glob read as md, and other.cfg stays plain text"
    );
    Ok(())
}

#[test]
fn a_mapped_file() -> TestResult {
    let suite = Suite::new("check-formats-scope-extension");
    let root = project(&suite, "scope-extension", &with_formats("  txt: md\n"));
    root.file(
        "styles/Team/Alpha.yml",
        indoc! {r#"
            extends: existence
            message: "Found '%s'."
            level: warning
            scope: text.md
            tokens: [alpha]
        "#},
    );
    root.file(
        "styles/Team/Beta.yml",
        indoc! {r#"
            extends: existence
            message: "Found '%s'."
            level: warning
            scope: text & ~heading.md
            tokens: [beta]
        "#},
    );
    root.file(
        "styles/Team/Gamma.yml",
        indoc! {r#"
            extends: existence
            message: "Found '%s'."
            level: warning
            scope: text.txt
            tokens: [gamma]
        "#},
    );
    root.file(
        "a.txt",
        indoc! {"
        # beta

        beta alpha gamma.
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "a.txt:3:1: warning Team.Beta: Found 'beta'.",
            "a.txt:3:6: warning Team.Alpha: Found 'alpha'.",
            "a.txt:3:12: warning Team.Gamma: Found 'gamma'.",
            "3 alerts in 1 file",
        ],
        "text.md selects the text of a.txt, ~heading.md leaves out its heading, and text.txt still selects it"
    );
    Ok(())
}

#[test]
fn an_extension_entry_comes_before_a_glob() -> TestResult {
    let suite = Suite::new("check-formats-order");
    let root = project(
        &suite,
        "order",
        &with_formats(&indent::two(indoc! {"
        txt: text
        '*': md
    "})),
    );
    root.file(
        "a.txt",
        indoc! {"
        ```
        very
        ```
    "},
    );
    root.file(
        "b.cfg",
        indoc! {"
        ```
        very
        ```
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "a.txt:2:1: warning Team.Filler: Remove 'very'.",
            "1 alert in 2 files",
        ]
    );
    Ok(())
}

#[test]
fn an_unknown_reader_or_a_bad_glob_in_formats_is_refused() -> TestResult {
    let suite = Suite::new("check-formats-bad");
    let reader = project(&suite, "reader", &with_formats("  toml: loud\n"));
    let reader_result = run(reader.path(), &["check"], &[])?;
    assert_eq!(
        reader_result.code, 2,
        "{}{}",
        reader_result.out, reader_result.err
    );
    let glob = project(&suite, "glob", &with_formats("  'a[': md\n"));
    let glob_result = run(glob.path(), &["check"], &[])?;
    assert_eq!(
        glob_result.code, 2,
        "{}{}",
        glob_result.out, glob_result.err
    );
    insta::assert_snapshot!(reader_result.err.trim(), @"failed .config/hakkiri.yaml: line 2: toml: `loud` is not a language hakkiri reads: use Markdown, MDX, Rust, TypeScript, TSX, JavaScript, Go, Swift, YAML, TOML, Shell or Text");
    insta::assert_snapshot!(glob_result.err.trim(), @"failed .config/hakkiri.yaml: line 2: a[: is not a glob: error parsing glob '**/a[': unclosed character class; missing ']'");
    Ok(())
}

#[test]
fn another_name_of_the_reader() -> TestResult {
    let suite = Suite::new("check-formats-name");
    let root = project(&suite, "name", &with_formats("  txt: markdown\n"));
    root.file(
        "a.txt",
        indoc! {"
        ```
        very
        ```
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.lines(), ["0 alerts in 1 file"], "a.txt reads as md");
    Ok(())
}

#[test]
fn a_language_with_no_reader() -> TestResult {
    let suite = Suite::new("check-formats-no-reader");
    let root = project(&suite, "no-reader", &with_formats("  cfg: python\n"));
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.err.contains(
            "`python` is not a language hakkiri reads: use Markdown, MDX, Rust, TypeScript, TSX, JavaScript, Go, Swift, YAML, TOML, Shell or Text"
        ),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn on_unknown_warn_skips_the_file_with_a_warning() -> TestResult {
    let suite = Suite::new("check-on-unknown-warn");
    let root = unknown(&suite, "warn", ALL);
    let result = run(root.path(), &["check", "--on-unknown", "warn"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines(), ["0 alerts in 1 file"]);
    assert_eq!(result.err, UNKNOWN_WARNING);
    Ok(())
}

#[test]
fn a_text_file_under_on_unknown_warn() -> TestResult {
    let suite = Suite::new("check-on-unknown-warn-text");
    let root = unknown(&suite, "warn-text", ALL);
    root.file("notes.txt", "This is very good.\n");
    let result = run(root.path(), &["check", "--on-unknown", "warn"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "notes.txt:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 2 files",
        ]
    );
    assert_eq!(result.err, UNKNOWN_WARNING);
    Ok(())
}

#[test]
fn on_unknown_error_fails_the_run() -> TestResult {
    let suite = Suite::new("check-on-unknown-error");
    let root = unknown(&suite, "error", ALL);
    let result = run(root.path(), &["check", "--on-unknown", "error"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .out
            .contains("failed x.cfg: no reader reads this file, so it is not linted"),
        "{}",
        result.out
    );
    Ok(())
}

#[test]
fn on_unknown_ignore_skips_the_file_with_no_message() -> TestResult {
    let suite = Suite::new("check-on-unknown-ignore");
    let root = unknown(&suite, "ignore", ALL);
    let result = run(root.path(), &["check", "--on-unknown", "ignore"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines(), ["0 alerts in 1 file"]);
    assert_eq!(result.err, "");
    Ok(())
}

#[test]
fn a_file_no_glob_selects_draws_no_unknown_warning() -> TestResult {
    let suite = Suite::new("check-on-unknown-unselected");
    let root = unknown(
        &suite,
        "unselected",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
        "},
    );
    let result = run(root.path(), &["check", "--on-unknown", "warn"], &[])?;
    assert_eq!(result.err, "");
    Ok(())
}

#[test]
fn the_flag_then_the_variable_then_the_config_decide_on_unknown() -> TestResult {
    let suite = Suite::new("check-on-unknown-order");
    let config = formatdoc!(
        "
        on_unknown: error
        {ALL}"
    );
    let root = unknown(&suite, "order", &config);
    let from_config = run(root.path(), &["check"], &[])?;
    assert_eq!(from_config.code, 2, "{}", from_config.out);
    let variable = run(root.path(), &["check"], &[("HAKKIRI_ON_UNKNOWN", "ignore")])?;
    assert_eq!(variable.code, 0, "the variable beats the config");
    assert_eq!(variable.err, "");
    let flag = run(
        root.path(),
        &["check", "--on-unknown", "warn"],
        &[("HAKKIRI_ON_UNKNOWN", "ignore")],
    )?;
    assert_eq!(flag.err, UNKNOWN_WARNING, "the flag beats the variable");
    Ok(())
}

#[test]
fn an_unknown_on_unknown_word_is_refused() -> TestResult {
    let suite = Suite::new("check-on-unknown-bad");
    let root = project(&suite, "bad", "on_unknown: loud\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(result.err.contains("loud"), "{}", result.err);
    Ok(())
}

#[test]
fn one_broken_mdx_file() -> TestResult {
    let suite = Suite::new("check-broken");
    let root = project(
        &suite,
        "broken",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.{md,mdx}': {styles: [Team]}
        "},
    );
    root.file("bad.mdx", "<div>\n");
    root.file("good.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", result.err);
    let lines = result.lines();
    assert_eq!(
        lines.first(),
        Some(&"good.md:1:9: warning Team.Filler: Remove 'very'.")
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("failed bad.mdx: ")),
        "{lines:?}"
    );
    assert_eq!(lines.last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_clean_run() -> TestResult {
    let suite = Suite::new("check-clean");
    let root = project(&suite, "clean", CONFIG);
    for name in ["a.md", "b.md", "c.md"] {
        root.file(name, "All fine here.\n");
    }
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines(), ["0 alerts in 3 files"]);
    Ok(())
}

#[rstest]
#[case::valid("valid", &["check", "--format", "json"], 0)]
#[case::bogus("bogus", &["check", "--bogus", "--format", "json"], 2)]
fn json_holds_no_escape_byte_under_forced_colour(
    #[case] name: &str,
    #[case] args: &[&str],
    #[case] expected_code: i32,
) -> TestResult {
    let suite = Suite::new(&format!("check-json-{name}"));
    let root = project(&suite, "json", CONFIG);
    root.file("a.md", "This is very good.\n");
    let forced = [
        ("CLICOLOR_FORCE", "1"),
        ("FORCE_COLOR", "3"),
        ("COLORTERM", "truecolor"),
    ];
    let result = run(root.path(), args, &forced)?;
    assert!(
        !result.out.contains('\u{1b}') && !result.err.contains('\u{1b}'),
        "{args:?}: {}{}",
        result.out,
        result.err
    );
    let payload = if expected_code == 2 { &result.err } else { &result.out };
    let json: Value = serde_json::from_str(payload)?;
    assert_eq!(result.code, expected_code);
    if expected_code == 0 {
        let alerts = json["alerts"].as_array().ok_or("no alerts array")?;
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0]["path"], "a.md");
        assert_eq!(alerts[0]["line"], 1);
        assert_eq!(alerts[0]["column"], 9);
        assert_eq!(alerts[0]["end_line"], 1);
        assert_eq!(alerts[0]["end_column"], 12);
        assert_eq!(alerts[0]["level"], "warning");
        assert_eq!(alerts[0]["rule"], "Team.Filler");
        assert_eq!(alerts[0]["match"], "very");
        assert_eq!(json["files"], 1);
        assert_eq!(json["failures"], Value::Array(Vec::new()));
    }
    Ok(())
}

#[test]
fn the_exit_status_follows_the_fail_level() -> TestResult {
    let suite = Suite::new("check-exit");
    let root = project(&suite, "exit", CONFIG);
    root.file("a.md", "This is very good.\n");
    assert_eq!(run(root.path(), &["check"], &[])?.code, 0);
    let lowered = run(root.path(), &["check", "--fail-level", "warning"], &[])?;
    assert_eq!(lowered.code, 1, "{}", lowered.err);
    let suggestion = run(root.path(), &["check", "--fail-level", "suggestion"], &[])?;
    assert_eq!(suggestion.code, 1);
    Ok(())
}

#[test]
fn an_alert_the_config_hides_does_not_fail() -> TestResult {
    let suite = Suite::new("check-hidden");
    let root = project(
        &suite,
        "hidden",
        indoc! {"
            level: error
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check", "--fail-level", "warning"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines(), ["0 alerts in 1 file"]);
    Ok(())
}

#[test]
fn a_failure_wins_over_an_alert() -> TestResult {
    let suite = Suite::new("check-failure");
    let root = project(
        &suite,
        "failure",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.{md,mdx}': {styles: [Team]}
        "},
    );
    root.file("bad.mdx", "<div>\n");
    root.file("hard.md", "This is terrible.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", result.err);
    insta::assert_snapshot!(result.out.trim(), @"
    hard.md:1:9: error Team.Harsh: Never 'terrible'.
    failed bad.mdx: MDX syntax error: 2:1: Expected a closing tag for `<div>` (1:1) (markdown-rs:end-tag-mismatch)
    1 alert in 1 file
    ");
    Ok(())
}

#[test]
fn a_broken_config_stops_the_run() -> TestResult {
    let suite = Suite::new("check-config");
    let root = project(
        &suite,
        "config",
        indoc! {"
            packages:
              - path: styles
            MinAlertLevel: warning
        "},
    );
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2);
    assert_eq!(result.out, "");
    assert!(
        result
            .err
            .contains("failed .config/hakkiri.yaml: line 3: unknown field `MinAlertLevel`"),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn a_missing_config_stops_the_run() -> TestResult {
    let suite = Suite::new("check-missing");
    let root = suite.scenario("missing");
    root.file("a.md", "Fine.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2);
    assert!(
        result.err.contains(".config/hakkiri.yaml"),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn a_variable_sets_a_flag_and_the_flag_wins() -> TestResult {
    let suite = Suite::new("check-env");
    let root = project(&suite, "env", CONFIG);
    root.file("a.md", "This is very good.\n");
    let from_variable = run(
        root.path(),
        &["check"],
        &[("HAKKIRI_FAIL_LEVEL", "warning")],
    )?;
    assert_eq!(from_variable.code, 1, "{}", from_variable.err);
    let flag_wins = run(
        root.path(),
        &["check", "--fail-level", "error"],
        &[("HAKKIRI_FAIL_LEVEL", "warning")],
    )?;
    assert_eq!(flag_wins.code, 0, "{}", flag_wins.err);
    let empty = run(root.path(), &["check"], &[("HAKKIRI_FAIL_LEVEL", "")])?;
    assert_eq!(empty.code, 0, "{}", empty.err);
    Ok(())
}

#[test]
fn the_variable_names_the_config() -> TestResult {
    let suite = Suite::new("check-config-env");
    let root = project(&suite, "config-env", "files: {}\n");
    root.file(".config/other.yaml", CONFIG);
    root.file("a.md", "This is very good.\n");
    let result = run(
        root.path(),
        &["check"],
        &[("HAKKIRI_CONFIG", ".config/other.yaml")],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_dot_slash_argument_matches_the_glob() -> TestResult {
    let suite = Suite::new("check-dot-slash");
    let root = project(&suite, "dot-slash", DOCS_CONFIG);
    root.file("docs/a.md", "This is very good.\n");
    let result = run(root.path(), &["check", "./docs"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines().first(),
        Some(&"docs/a.md:1:9: warning Team.Filler: Remove 'very'.")
    );
    Ok(())
}

#[test]
fn an_absolute_argument_matches_the_glob() -> TestResult {
    let suite = Suite::new("check-absolute");
    let root = project(&suite, "absolute", DOCS_CONFIG);
    let file = root.file("docs/a.md", "This is very good.\n");
    let argument = file.to_string_lossy().into_owned();
    let result = run(root.path(), &["check", &argument], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_parent_argument_matches_the_glob() -> TestResult {
    let suite = Suite::new("check-parent");
    let root = project(&suite, "parent", DOCS_CONFIG);
    root.file("docs/a.md", "This is very good.\n");
    root.file("other/b.md", "Fine.\n");
    let result = run(
        &root.path().join("other"),
        &["check", "../docs/a.md"],
        &[("HAKKIRI_CONFIG", "../.config/hakkiri.yaml")],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_file_outside_the_root_draws_a_warning() -> TestResult {
    let suite = Suite::new("check-outside");
    let root = nested(&suite, "outside");
    let result = run(
        &root.path().join("project"),
        &["check", "in.md", "../outside.md"],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    assert_eq!(result.err, OUTSIDE_WARNING);
    Ok(())
}

#[test]
fn upward_discovery_from_subdir_finds_config_and_lints_subdir() -> TestResult {
    let suite = Suite::new("check-upward-subdir");
    let root = project(
        &suite,
        "upward",
        indoc! {"
            packages:
              - path: styles
            files:
              '**/*.md': {styles: [Team]}
        "},
    );
    root.file("docs/sub/a.md", "This is very good.\n");
    root.file("root.md", "This is very good.\n");
    let result = run(&root.path().join("docs/sub"), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn config_yml_extension_is_discovered() -> TestResult {
    let suite = Suite::new("check-config-yml");
    let root = suite.scenario("yml");
    root.file("styles/Team/Filler.yml", FILLER);
    root.file(".config/hakkiri.yml", CONFIG);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ONLY_A);
    Ok(())
}

#[test]
fn dual_config_yaml_and_yml_fails_closed() -> TestResult {
    let suite = Suite::new("check-dual-config");
    let root = project(&suite, "dual", CONFIG);
    root.file(".config/hakkiri.yml", CONFIG);
    root.file("a.md", "Fine.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.err.contains("multiple config files found"),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn upward_discovery_stops_at_git_boundary() -> TestResult {
    let suite = Suite::new("check-git-boundary");
    let root = project(&suite, "boundary", CONFIG);
    root.file("child/.git/HEAD", "ref: refs/heads/main\n");
    root.file("child/a.md", "This is very good.\n");
    let result = run(&root.path().join("child"), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.err.contains(".config/hakkiri.yaml"),
        "{}",
        result.err
    );
    Ok(())
}
