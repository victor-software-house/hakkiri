//! Split integration tests for `check`.

use rstest::rstest;

use super::*;

#[test]
fn a_mixed_run_exits_by_the_alert_level() -> TestResult {
    let suite = Suite::new("check-mixed");
    let root = nested(&suite, "mixed");
    let result = run(
        &root.path().join("project"),
        &["check", "--fail-level", "warning", "in.md", "../outside.md"],
        &[],
    )?;
    assert_eq!(result.code, 1);
    assert_eq!(result.err, OUTSIDE_WARNING);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn json_keeps_the_warning_on_standard_error() -> TestResult {
    let suite = Suite::new("check-outside-json");
    let root = nested(&suite, "outside-json");
    let project = root.path().join("project");
    let mixed = run(
        &project,
        &["check", "--format", "json", "in.md", "../outside.md"],
        &[],
    )?;
    assert_eq!(mixed.code, 0, "{}", mixed.err);
    assert_eq!(mixed.err, OUTSIDE_WARNING);
    let json: Value = serde_json::from_str(&mixed.out)?;
    assert_eq!(json["files"], 1);
    assert_eq!(json["alerts"].as_array().map(Vec::len), Some(1));
    assert_eq!(json["failures"].as_array().map(Vec::len), Some(0));
    let none = run(
        &project,
        &["check", "--format", "json", "../outside.md"],
        &[],
    )?;
    assert_eq!(none.code, 2);
    assert_eq!(none.err, OUTSIDE_WARNING);
    let json: Value = serde_json::from_str(&none.out)?;
    assert_eq!(json["failures"][0]["config"], ".config/hakkiri.yaml");
    assert!(
        json["failures"][0]["message"]
            .as_str()
            .is_some_and(|message| message.contains("project root")),
        "{}",
        none.out
    );
    Ok(())
}

#[test]
fn quiet_keeps_the_warning() -> TestResult {
    let suite = Suite::new("check-outside-quiet");
    let root = nested(&suite, "outside-quiet");
    let result = run(
        &root.path().join("project"),
        &["check", "--quiet", "in.md", "../outside.md"],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.out, "");
    assert_eq!(result.err, OUTSIDE_WARNING);
    Ok(())
}

#[test]
fn a_missing_package_folder_is_a_config_error() -> TestResult {
    let suite = Suite::new("check-no-package");
    let root = suite.scenario("no-package");
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", "Fine.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2);
    assert!(
        result.err.contains("line 2: path: `styles`"),
        "{}",
        result.err
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_walk_does_not_enter_a_symlink_to_a_package_folder() -> TestResult {
    let suite = Suite::new("check-link-package");
    let root = project(&suite, "link-package", CONFIG);
    root.file("docs/a.md", "This is very good.\n");
    root.file("styles/Team/notes.md", "This is very good.\n");
    symlink("../styles", root.path().join("docs/styles"))?;
    let walked = run(root.path(), &["check", "docs"], &[])?;
    assert_eq!(walked.code, 0, "{}", walked.err);
    assert_eq!(walked.lines().last(), Some(&"1 alert in 1 file"));
    let named = run(root.path(), &["check", "styles"], &[])?;
    assert_eq!(named.code, 0, "{}", named.err);
    assert_eq!(named.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn no_path_under_the_root_exits_2() -> TestResult {
    let suite = Suite::new("check-none-under");
    let root = nested(&suite, "none-under");
    let result = run(
        &root.path().join("project"),
        &["check", "../outside.md"],
        &[],
    )?;
    assert_eq!(result.code, 2);
    let root_str = root.path().to_string_lossy();
    insta::assert_snapshot!(
        result.out.replace(root_str.as_ref(), "<ROOT>").trim(),
        @"
    failed .config/hakkiri.yaml: no path given lies under the project root `<ROOT>/project`, so nothing was linted
    0 alerts in 0 files
    "
    );
    insta::assert_snapshot!(result.err.trim(), @"warning ../outside.md: outside the project root, so no glob matches it and it is not linted");
    Ok(())
}

#[test]
fn a_config_elsewhere_puts_the_current_directory_outside_the_root() -> TestResult {
    let suite = Suite::new("check-config-elsewhere");
    let root = nested(&suite, "config-elsewhere");
    root.file("other/hakkiri.yaml", "files: {}\n");
    let result = run(
        &root.path().join("project"),
        &["check"],
        &[("HAKKIRI_CONFIG", "../other/hakkiri.yaml")],
    )?;
    assert_eq!(result.code, 2);
    assert!(
        result
            .err
            .starts_with("warning .: outside the project root"),
        "{}",
        result.err
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_root_reached_through_a_symlink_still_matches() -> TestResult {
    let suite = Suite::new("check-root-link");
    let root = nested(&suite, "root-link");
    symlink(root.path().join("project"), root.path().join("link"))?;
    let result = run(
        root.path(),
        &["check", "link/in.md"],
        &[("HAKKIRI_CONFIG", "link/.config/hakkiri.yaml")],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    assert_eq!(result.err, "");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_file_symlink_matches_by_the_name_it_is_reached_by() -> TestResult {
    let suite = Suite::new("check-file-link");
    let root = suite.scenario("file-link");
    root.file("styles/Team/Filler.yml", FILLER);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              'docs/**': {styles: [Team]}
        "},
    );
    root.file("shared/a.md", "This is very good.\n");
    root.file("outside/b.md", "This is very good.\n");
    test_support::mkdir_p(&root.path().join("docs"))?;
    symlink("../shared/a.md", root.path().join("docs/a.md"))?;
    symlink("../outside/b.md", root.path().join("docs/b.md"))?;
    let result = run(root.path(), &["check", "docs", "shared/a.md"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "docs/a.md:1:9: warning Team.Filler: Remove 'very'.",
            "docs/b.md:1:9: warning Team.Filler: Remove 'very'.",
            "2 alerts in 2 files",
        ]
    );
    Ok(())
}

#[test]
fn a_walk_from_another_folder_skips_the_package_folders() -> TestResult {
    let suite = Suite::new("check-walk-skip");
    let root = project(
        &suite,
        "walk-skip",
        indoc! {"
            packages:
              - path: styles
            files:
              '**/*.md': {styles: [Team]}
        "},
    );
    root.file("docs/a.md", "This is very good.\n");
    root.file("styles/Team/notes.md", "This is very good.\n");
    root.file("other/.keep", "");
    let result = run(
        &root.path().join("other"),
        &["check", ".."],
        &[("HAKKIRI_CONFIG", "../.config/hakkiri.yaml")],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "../docs/a.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn a_file_named_two_ways_is_linted_once() -> TestResult {
    let suite = Suite::new("check-twice-path");
    let root = project(&suite, "twice", CONFIG);
    root.file("docs/a.md", "This is very good.\n");
    root.file("docs/sub/.keep", "");
    let result = run(
        &root.path().join("docs/sub"),
        &["check", "../a.md", "..", "../../docs/a.md"],
        &[("HAKKIRI_CONFIG", "../../.config/hakkiri.yaml")],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "../a.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_walk_from_a_folder_that_holds_the_root_leaves_the_siblings_alone() -> TestResult {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    let suite = Suite::new("check-prune");
    let root = nested(&suite, "prune");
    let locked = root.path().join("sibling/locked");
    test_support::mkdir_p(&locked)?;
    fs::set_permissions(&locked, Permissions::from_mode(0o000))?;
    let result = run(&root.path().join("project"), &["check", ".."], &[]);
    fs::set_permissions(&locked, Permissions::from_mode(0o755))?;
    let result = result?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_missing_path_is_one_failure() -> TestResult {
    let suite = Suite::new("check-missing-path");
    let root = project(&suite, "missing-path", CONFIG);
    root.file("a.md", "Fine.\n");
    let result = run(root.path(), &["check", "typo.md"], &[])?;
    assert_eq!(result.code, 2);
    insta::assert_snapshot!(result.out.trim(), @"
    failed typo.md: No such file or directory (os error 2)
    0 alerts in 0 files
    ");
    Ok(())
}

#[test]
fn a_package_path_is_read_from_the_root() -> TestResult {
    let suite = Suite::new("check-root-package");
    let root = project(&suite, "root-package", DOCS_CONFIG);
    root.file("docs/a.md", "This is very good.\n");
    root.file("other/.keep", "");
    let result = run(
        &root.path().join("other"),
        &["check", "../docs"],
        &[("HAKKIRI_CONFIG", "../.config/hakkiri.yaml")],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_level_hides_the_lower_alerts() -> TestResult {
    let suite = Suite::new("check-level");
    let root = project(
        &suite,
        "level",
        indoc! {"
            level: warning
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", "This is very good, maybe.\n");
    let result = run(root.path(), &["check"], &[])?;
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
fn two_globs_apply_in_order() -> TestResult {
    let suite = Suite::new("check-globs");
    let root = project(
        &suite,
        "globs",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.{md,rs}': {styles: [Team]}
              '*.rs': {Team.Filler: off}
        "},
    );
    root.file("a.md", "This is very good.\n");
    root.file("a.rs", "// This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 2 files",
        ]
    );
    Ok(())
}

#[test]
fn a_file_no_glob_matches_is_not_linted() -> TestResult {
    let suite = Suite::new("check-unmatched");
    let root = project(
        &suite,
        "unmatched",
        indoc! {"
            packages:
              - path: styles
            files:
              'docs/*.md': {styles: [Team]}
        "},
    );
    root.file("docs/a.md", "This is very good.\n");
    root.file("README.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "docs/a.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn an_empty_styles_list_skips_the_files() -> TestResult {
    let suite = Suite::new("check-empty");
    let root = project(
        &suite,
        "empty",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
              CHANGELOG.md: {styles: []}
        "},
    );
    root.file("README.md", "This is very good.\n");
    root.file("CHANGELOG.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "README.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn a_rule_name_sets_the_level() -> TestResult {
    let suite = Suite::new("check-rule-level");
    let root = project(
        &suite,
        "rule-level",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team], Team.Filler: error}
        "},
    );
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: error Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn a_rule_name_ends_at_the_first_dot_of_its_file_name() -> TestResult {
    let suite = Suite::new("check-first-dot");
    let root = suite.scenario("first-dot");
    root.file("styles/Team/Terms.custom.yml", FILLER);
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Terms: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn a_rule_in_a_folder_under_a_style_is_named_by_every_folder() -> TestResult {
    let suite = Suite::new("check-nested");
    let root = suite.scenario("nested");
    root.file("styles/Team/Sub/Bar.yml", FILLER);
    root.file("styles/Team/Sub/Deep/Baz.yml", HARSH);
    root.file(
        "styles/Team/Sub/Bar.test.yml",
        indoc! {"
            - name: cases
              input: very
              contains: Team.Sub.Bar
        "},
    );
    root.file("styles/Team/_draft/Old.yml", "not: a rule\n");
    root.file("styles/Team/.hidden/Old.yml", "not: a rule\n");
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file("a.md", "This is very terrible.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Team.Sub.Bar: Remove 'very'.",
            "a.md:1:14: error Team.Sub.Deep.Baz: Never 'terrible'.",
            "2 alerts in 1 file",
        ]
    );
    Ok(())
}

#[rstest]
fn two_files_with_one_rule_name_are_refused(
    #[values("Team.Terms", "Terms.yml", "Terms.custom.yml")] part: &str,
) -> TestResult {
    let suite = Suite::new(&format!("check-clash-{}", part.replace('.', "-")));
    let root = suite.scenario("clash");
    root.file("styles/Team/Terms.yml", FILLER);
    root.file("styles/Team/Terms.custom.yml", HARSH);
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", result.out);
    assert!(result.err.contains(part), "{part}: {}", result.err);
    Ok(())
}

#[test]
fn a_rule_name_with_a_bracket_is_refused() -> TestResult {
    let suite = Suite::new("check-bracket");
    let root = suite.scenario("bracket");
    root.file("styles/Team/Weird[max].yml", FILLER);
    root.file(".config/hakkiri.yaml", CONFIG);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", result.out);
    assert!(result.err.contains("Team.Weird[max]"), "{}", result.err);
    Ok(())
}

#[test]
fn a_name_clash_in_a_style_no_glob_lists_is_not_refused() -> TestResult {
    let suite = Suite::new("check-clash-unused");
    let root = suite.scenario("clash-unused");
    root.file("styles/Team/Terms.yml", FILLER);
    root.file("styles/Team/Terms.custom.yml", HARSH);
    root.file("styles/Other/Filler.yml", FILLER);
    root.file(".config/hakkiri.yaml", UNUSED_TEAM);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Other.Filler: Remove 'very'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_bracket_in_a_style_no_glob_lists_is_not_refused() -> TestResult {
    let suite = Suite::new("check-bracket-unused");
    let root = suite.scenario("bracket-unused");
    root.file("styles/Team/Weird[max].yml", FILLER);
    root.file("styles/Other/Filler.yml", FILLER);
    root.file(".config/hakkiri.yaml", UNUSED_TEAM);
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [
            "a.md:1:9: warning Other.Filler: Remove 'very'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_clash_is_refused_when_any_glob_lists_the_style() -> TestResult {
    let suite = Suite::new("check-clash-later-glob");
    let root = suite.scenario("clash-later-glob");
    root.file("styles/Team/Terms.yml", FILLER);
    root.file("styles/Team/Terms.custom.yml", HARSH);
    root.file("styles/Other/Filler.yml", FILLER);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Other]}
              '*.txt': {styles: [Team]}
        "},
    );
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", result.out);
    assert!(result.err.contains("Team.Terms"), "{}", result.err);
    Ok(())
}

#[test]
fn a_misspelled_rule_name_is_refused() -> TestResult {
    let suite = Suite::new("check-misspelled");
    let root = project(
        &suite,
        "misspelled",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md':
                styles: [Team]
                Team.Fillr: off
        "},
    );
    root.file("a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2);
    assert!(
        result
            .err
            .contains("line 6: Team.Fillr: is not a rule in any style the config loads"),
        "{}",
        result.err
    );
    Ok(())
}
