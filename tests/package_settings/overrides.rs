//! Split integration tests for `package_settings`.

use rstest::rstest;

use super::*;

#[test]
fn the_project_config_is_not_a_package_top_when_the_styles_sit_in_the_root() -> TestResult {
    let suite = Suite::new("package-settings-self");
    let root = suite.scenario("self");
    root.file("styles/Team/Filler.yml", FILLER);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", TEXT);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("a.md", "warning"), "1 alert in 1 file".into()]);
    Ok(())
}

#[test]
fn another_config_in_the_root_is_not_a_package_top_either() -> TestResult {
    let suite = Suite::new("package-settings-other-config");
    let root = suite.scenario("other");
    root.file("styles/Team/Filler.yml", FILLER);
    root.file(
        "cfg.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file(".config/hakkiri.yaml", "NotAKey: 1\n");
    root.file("a.md", TEXT);
    let result = run(root.path(), &["check", "--config", "cfg.yaml"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [very("a.md", "warning").as_str(), "1 alert in 1 file"]
    );
    Ok(())
}

#[test]
fn a_styles_folder_with_another_name_has_no_top() -> TestResult {
    let suite = Suite::new("package-settings-name");
    let root = suite.scenario("name");
    root.file("pkg/rules/Team/Filler.yml", FILLER);
    root.file("pkg/.config/hakkiri.yaml", "NotAKey: 1\n");
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: pkg/rules
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", TEXT);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("a.md", "warning"), "1 alert in 1 file".into()]);
    Ok(())
}

#[test]
fn a_package_a_package_lists_is_fetched_and_its_styles_run() -> TestResult {
    let suite = Suite::new("package-settings-fetched");
    let server = Server::start()?;
    let base = serve(&server, "/base.zip", &[("styles/Team/Filler.yml", FILLER)])?;
    let settings = formatdoc!(
        "
        packages:
          {base}
        files:
          '*.md': {{styles: [Team]}}
    "
    );
    let top = serve(&server, "/top.zip", &[(".config/hakkiri.yaml", &settings)])?;
    let root = listing(&suite, "project", &[&top]);
    let result = check_cached(&suite, &root, "cache")?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [very("a.md", "warning").as_str(), "1 alert in 1 file"]
    );
    Ok(())
}

#[test]
fn the_settings_of_a_package_override_those_of_the_packages_it_lists() -> TestResult {
    let suite = Suite::new("package-settings-nested-order");
    let server = Server::start()?;
    let base = serve(
        &server,
        "/base.zip",
        &[
            ("styles/Team/Filler.yml", FILLER),
            (
                ".config/hakkiri.yaml",
                indoc! {"
                    files:
                      '*.md': {styles: [Team], Team.Filler: error}
                "},
            ),
        ],
    )?;
    let settings = formatdoc!(
        "
        packages:
          {base}
        files:
          '*.md': {{Team.Filler: suggestion}}
    "
    );
    let top = serve(&server, "/top.zip", &[(".config/hakkiri.yaml", &settings)])?;
    let root = listing(&suite, "project", &[&top]);
    let result = check_cached(&suite, &root, "cache")?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [very("a.md", "suggestion").as_str(), "1 alert in 1 file"]
    );
    Ok(())
}

#[test]
fn a_package_named_twice_loads_once() -> TestResult {
    let suite = Suite::new("package-settings-twice");
    let server = Server::start()?;
    let base = serve(
        &server,
        "/base.zip",
        &[
            ("styles/Team/Filler.yml", FILLER),
            (
                ".config/hakkiri.yaml",
                indoc! {"
                    files:
                      '*.md': {styles: [Team]}
                "},
            ),
        ],
    )?;
    let settings = formatdoc!(
        "
        packages:
          {base}
    "
    );
    let top = serve(&server, "/top.zip", &[(".config/hakkiri.yaml", &settings)])?;
    let root = listing(&suite, "project", &[&base, &top]);
    let result = check_cached(&suite, &root, "cache")?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [very("a.md", "warning").as_str(), "1 alert in 1 file"]
    );
    Ok(())
}

#[test]
fn a_chain_of_ten_packages_loads() -> TestResult {
    let suite = Suite::new("package-settings-ten");
    let server = Server::start()?;
    let root = chain(&suite, &server, "project", 10)?;
    let result = check_cached(&suite, &root, "cache")?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(
        result.lines(),
        [very("a.md", "warning").as_str(), "1 alert in 1 file"]
    );
    Ok(())
}

#[test]
fn a_chain_of_eleven_packages_is_an_error() -> TestResult {
    let suite = Suite::new("package-settings-eleven");
    let server = Server::start()?;
    let root = chain(&suite, &server, "project", 11)?;
    let result = check_cached(&suite, &root, "cache")?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("is over the limit of 10 packages in a chain"),
        "{}",
        result.err
    );
    Ok(())
}

#[rstest]
#[case::gitignore(2, "gitignore")]
#[case::fail_level(3, "fail_level")]
#[case::on_unmatched(4, "on_unmatched")]
#[case::on_unknown(5, "on_unknown")]
#[case::ignore(6, "ignore")]
#[case::on_unused_ignore(7, "on_unused_ignore")]
#[case::on_missing_reason(8, "on_missing_reason")]
#[case::generated(9, "generated")]
fn a_package_that_sets_a_run_option_is_an_error(
    #[case] line: usize,
    #[case] key: &str,
) -> TestResult {
    let suite = Suite::new(&format!("package-settings-run-options-{key}"));
    let root = project(
        &suite,
        "run-options",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files: {}
            gitignore: false
            fail_level: warning
            on_unmatched: error
            on_unknown: warn
            ignore: [CHANGELOG.md]
            on_unused_ignore: error
            on_missing_reason: error
            generated: true
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    let want = format!(
        "failed pkg/.config/hakkiri.yaml: line {line}: {key}: belongs to the project's config"
    );
    assert!(result.err.contains(&want), "{}", result.err);
    Ok(())
}

#[test]
fn an_empty_styles_list_in_a_package_is_an_error() -> TestResult {
    let suite = Suite::new("package-settings-empty-styles");
    let root = project(
        &suite,
        "empty-styles",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.md': {styles: []}
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    insta::assert_snapshot!(result.err.trim(), @"failed pkg/.config/hakkiri.yaml: line 2: styles: is empty: list a style, or remove the key");
    Ok(())
}

#[test]
fn a_package_settings_yml_is_discovered_and_dual_files_fail() -> TestResult {
    let suite = Suite::new("package-settings-yml");
    let root = project(
        &suite,
        "yml",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yml",
        indoc! {"
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", TEXT);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("a.md", "warning"), "1 alert in 1 file".into()]);
    root.file("pkg/.config/hakkiri.yaml", "files: {}\n");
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
fn a_package_maps_extensions_and_the_project_overrides_it() -> TestResult {
    let suite = Suite::new("package-settings-formats");
    let root = project(
        &suite,
        "formats",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            formats:
              txt: md
            files:
              '*': {styles: [Team]}
        "},
    );
    root.file(
        "a.txt",
        indoc! {"
        ```
        very
        ```
    "},
    );
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    insta::assert_snapshot!(lines.join("\n"), @"
    a.md:1:9: warning Team.Filler: Remove 'very'.
    1 alert in 5 files
    ");
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            formats:
              txt: text
            packages:
              - path: pkg/styles
        "},
    );
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    insta::assert_snapshot!(lines.join("\n"), @"
    a.md:1:9: warning Team.Filler: Remove 'very'.
    a.txt:2:1: warning Team.Filler: Remove 'very'.
    2 alerts in 5 files
    ");
    Ok(())
}

#[rstest]
#[case::fail_level("fail-level", "line 2: fail_level: belongs to the project's config")]
#[case::packages("packages", "line 5: path: is not allowed in a package's settings")]
fn a_refused_key_of_a_package_file_names_its_own_line_whatever_its_value_spans(
    #[case] name: &str,
    #[case] expected: &str,
) -> TestResult {
    let suite = Suite::new(&format!("package-settings-refused-key-lines-{name}"));
    let root = project(
        &suite,
        "refused",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            level: warning
            fail_level:
              error
            packages:
              - path:
                  ../own
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(result.err.contains(expected), "{expected}: {}", result.err);
    Ok(())
}
