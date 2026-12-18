//! Split integration tests for `package_settings`.

use rstest::rstest;

use super::*;

#[test]
fn styles_add_up_under_the_same_glob_and_replace_under_another() -> TestResult {
    let suite = Suite::new("package-settings-styles");
    let settings = indoc! {"
        files:
          '*.md': {styles: [Team]}
    "};
    let both = [
        very("a.md", "warning"),
        "a.md:1:14: warning Other.Plain: Drop 'good'.".to_owned(),
        "2 alerts in 1 file".to_owned(),
    ];

    let root = project(
        &suite,
        "same",
        indoc! {"
            packages:
              - path: pkg/styles
              - path: own/styles
            files:
              '*.md': {styles: [Other]}
        "},
    );
    root.file("pkg/.config/hakkiri.yaml", settings);
    let (_, lines, err) = check(&root)?;
    assert_eq!(lines, both, "{err}");

    let root = project(
        &suite,
        "other",
        indoc! {"
            packages:
              - path: pkg/styles
              - path: own/styles
            files:
              'docs/*.md': {styles: [Other]}
        "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.md': {styles: [Team], Team.Filler: error}
        "},
    );
    root.file("docs/a.md", TEXT);
    let (_, lines, err) = check(&root)?;
    assert_eq!(
        lines,
        [
            very("a.md", "error").as_str(),
            very("docs/a.md", "error").as_str(),
            "docs/a.md:1:14: warning Other.Plain: Drop 'good'.",
            "3 alerts in 2 files"
        ],
        "{err}"
    );

    let root = project(
        &suite,
        "empty",
        indoc! {"
            packages:
              - path: pkg/styles
              - path: own/styles
            files:
              '*.md': {styles: []}
        "},
    );
    root.file("pkg/.config/hakkiri.yaml", settings);
    let (_, lines, err) = check(&root)?;
    assert!(
        lines.iter().all(|line| !line.contains("Team.")),
        "{lines:?}{err}"
    );
    Ok(())
}

#[test]
fn at_equal_specificity_the_project_beats_a_package() -> TestResult {
    let suite = Suite::new("package-settings-tie");
    let root = project(
        &suite,
        "tie",
        indoc! {"
            packages:
              - path: pkg/styles
            files:
              '*.md': {Team.Filler: warning}
        "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.md': {Team.Filler: error}
        "},
    );
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("a.md", "warning"), "1 alert in 1 file".into()]);
    Ok(())
}

#[test]
fn a_skip_list_with_alternatives_ranks_as_the_alternative_that_matches() -> TestResult {
    let suite = Suite::new("package-settings-skip-list");
    let root = project(
        &suite,
        "skip-list",
        indoc! {"
            packages:
              - path: pkg/styles
            files:
              '{CHANGELOG.md,notes/**}': {styles: []}
        "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.{md,mdx,rs}': {styles: [Team]}
        "},
    );
    root.file("CHANGELOG.md", TEXT);
    root.file("notes/b.md", TEXT);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("a.md", "warning"), "1 alert in 1 file".into()]);
    Ok(())
}

#[test]
fn a_forced_level_beats_a_more_specific_off() -> TestResult {
    let suite = Suite::new("package-settings-forced-level");
    let root = project(
        &suite,
        "forced",
        indoc! {"
            packages:
              - path: pkg/styles
            files:
              '*.md': {Team.Filler: !override error}
        "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              'docs/**/*.md': {Team.Filler: off}
        "},
    );
    root.file("docs/a.md", TEXT);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 1, "{err}");
    assert_eq!(
        lines,
        [
            very("a.md", "error"),
            very("docs/a.md", "error"),
            "2 alerts in 2 files".into()
        ]
    );
    Ok(())
}

#[rstest]
#[case::code_span_size(
    "code-span-size",
    "failed pkg/.config/hakkiri.yaml: line 1: code_span_size: `!override` is not allowed in a package's settings"
)]
#[case::rule(
    "rule",
    "failed pkg/.config/hakkiri.yaml: line 4: Team.Filler: `!override` is not allowed in a package's settings"
)]
fn a_package_that_forces_a_value_is_an_error_naming_its_line(
    #[case] name: &str,
    #[case] expected: &str,
) -> TestResult {
    let suite = Suite::new(&format!("package-settings-package-forces-{name}"));
    let root = project(
        &suite,
        "forces",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            code_span_size: !override 0
            files:
              '*.md':
                Team.Filler: !override off
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(result.err.contains(expected), "{expected}: {}", result.err);
    Ok(())
}

#[rstest]
#[case::code_span_size(
    "code-span-size",
    "failed .config/hakkiri.yaml: line 3: code_span_size: `!important` is not a tag hakkiri reads"
)]
#[case::rule(
    "rule",
    "failed .config/hakkiri.yaml: line 6: Team.Filler: `!important` is not a tag hakkiri reads"
)]
fn a_tag_other_than_override_is_an_error_naming_its_line(
    #[case] name: &str,
    #[case] expected: &str,
) -> TestResult {
    let suite = Suite::new(&format!("package-settings-other-tag-{name}"));
    let root = project(
        &suite,
        "tag",
        indoc! {"
            packages:
              - path: pkg/styles
            code_span_size: !important 2
            files:
              '*.md':
                Team.Filler: !important off
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(result.err.contains(expected), "{expected}: {}", result.err);
    Ok(())
}

#[test]
fn the_ignores_of_every_matching_glob_add_up() -> TestResult {
    let suite = Suite::new("package-settings-ignores-add-up");
    let root = ignoring(
        &suite,
        "add-up",
        &indent::two(indoc! {"
            'docs/*.md':
              token_ignores: ['(good)']
        "}),
    );
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        lines,
        [
            "a.md:1:14: warning Other.Plain: Drop 'good'.",
            "1 alert in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn a_forced_list_replaces_the_ignores_without_the_tag() -> TestResult {
    let suite = Suite::new("package-settings-ignores-forced");
    let root = ignoring(
        &suite,
        "forced",
        &indent::two(indoc! {"
            'docs/*.md':
              token_ignores: !override ['(good)']
        "}),
    );
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        lines,
        [
            "a.md:1:14: warning Other.Plain: Drop 'good'.",
            very("docs/a.md", "warning").as_str(),
            "2 alerts in 2 files"
        ]
    );
    Ok(())
}

#[test]
fn the_vocabularies_of_a_package_and_the_project_add_up() -> TestResult {
    let suite = Suite::new("package-settings-vocab");
    let package = |root: &Root<'_>| {
        root.file("pkg/styles/Team/Filler.yml", TERMS);
        root.file("pkg/styles/config/vocabularies/Docs/accept.txt", "GitHub\n");
        root.file(
            "pkg/.config/hakkiri.yaml",
            indoc! {"
                vocab: [Docs]
                files:
                  '*.md': {styles: [Team]}
            "},
        );
        root.file(
            "own/styles/config/vocabularies/Own/accept.txt",
            "Kubernetes\n",
        );
        root.file("a.md", "Use GitHub and Kubernetes here.\n");
    };

    let root = project(
        &suite,
        "package",
        indoc! {"
            packages:
              - path: pkg/styles
              - path: own/styles
        "},
    );
    package(&root);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        lines,
        [
            "a.md:1:16: warning Team.Filler: Remove 'Kubernetes'.",
            "1 alert in 1 file"
        ]
    );

    let root = project(
        &suite,
        "both",
        indoc! {"
            vocab: [Own]
            packages:
              - path: pkg/styles
              - path: own/styles
        "},
    );
    package(&root);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert!(
        lines.iter().all(|line| !line.contains("Team.Filler")),
        "{lines:?}"
    );
    Ok(())
}

#[rstest]
#[case::missing(
    "missing",
    indoc! {"
        packages:
          - path: pkg/styles
    "},
    false
)]
#[case::empty(
    "empty",
    indoc! {"
        vocab: []
        packages:
          - path: pkg/styles
    "},
    true
)]
fn an_empty_vocab_list_drops_the_names_of_the_packages(
    #[case] name: &str,
    #[case] config: &str,
    #[case] flagged: bool,
) -> TestResult {
    let suite = Suite::new(&format!("package-settings-vocab-clear-{name}"));
    let root = project(&suite, name, config);
    root.file("pkg/styles/Team/Filler.yml", TERMS);
    root.file("pkg/styles/config/vocabularies/Docs/accept.txt", "GitHub\n");
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            vocab: [Docs]
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", "Use GitHub here.\n");
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{name}: {err}");
    assert_eq!(
        lines.iter().any(|line| line.contains("Remove 'GitHub'")),
        flagged,
        "{name}: {lines:?}"
    );
    Ok(())
}

#[test]
fn a_later_package_can_clear_the_vocabularies_of_an_earlier_one() -> TestResult {
    let suite = Suite::new("package-settings-vocab-later");
    let root = project(
        &suite,
        "package",
        indoc! {"
            packages:
              - path: pkg/styles
              - path: later/styles
        "},
    );
    root.file("pkg/styles/Team/Filler.yml", TERMS);
    root.file("pkg/styles/config/vocabularies/Docs/accept.txt", "GitHub\n");
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            vocab: [Docs]
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("later/styles/.keep", "");
    root.file("later/.config/hakkiri.yaml", "vocab: []\n");
    root.file("a.md", "Use GitHub here.\n");
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert!(
        lines.iter().any(|line| line.contains("Remove 'GitHub'")),
        "{lines:?}"
    );
    Ok(())
}

#[rstest]
#[case::same("same", "'*.md': {vocab: []}", true, true, false)]
#[case::same_a("same-a", "'a.md': {vocab: []}", false, false, true)]
#[case::other("other", "'[ab].md': {vocab: []}", false, false, false)]
#[case::missing("missing", "'*.md': {styles: [Team]}", false, false, false)]
fn an_empty_vocab_in_a_glob_clears_only_the_lists_of_the_same_glob_text(
    #[case] name: &str,
    #[case] glob: &str,
    #[case] a_github: bool,
    #[case] b_github: bool,
    #[case] a_kubernetes: bool,
) -> TestResult {
    let suite = Suite::new(&format!("package-settings-vocab-glob-{name}"));
    // The package's `*.md` glob lists `Docs`, which accepts `GitHub`.
    // Its `a.md` glob lists `Own`, which accepts `Kubernetes`.
    // Both globs match `a.md`, and only the first matches `b.md`.
    let write = |root: &Root<'_>| {
        root.file("pkg/styles/Team/Filler.yml", TERMS);
        root.file("pkg/styles/config/vocabularies/Docs/accept.txt", "GitHub\n");
        root.file(
            "pkg/styles/config/vocabularies/Own/accept.txt",
            "Kubernetes\n",
        );
        root.file(
            "pkg/.config/hakkiri.yaml",
            indoc! {"
                files:
                  '*.md':
                    styles: [Team]
                    vocab: [Docs]
                  'a.md':
                    vocab: [Own]
            "},
        );
        root.file("a.md", "Use GitHub and Kubernetes here.\n");
        root.file("b.md", "Use GitHub and Kubernetes here.\n");
    };
    let flagged = |lines: &[String], file: &str, word: &str| {
        lines
            .iter()
            .any(|line| line.starts_with(file) && line.contains(&format!("Remove '{word}'")))
    };
    // The glob the project writes, and whether `GitHub` is flagged in `a.md`
    // and in `b.md`, and `Kubernetes` in `a.md`. `Kubernetes` is flagged in
    // `b.md` whatever the project writes.
    let root = project(
        &suite,
        name,
        &formatdoc!(
            "
            packages:
              - path: pkg/styles
            files:
              {glob}
        "
        ),
    );
    write(&root);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{name}: {err}");
    assert_eq!(
        flagged(&lines, "a.md", "GitHub"),
        a_github,
        "{name}: {lines:?}"
    );
    assert_eq!(
        flagged(&lines, "b.md", "GitHub"),
        b_github,
        "{name}: {lines:?}"
    );
    assert_eq!(
        flagged(&lines, "a.md", "Kubernetes"),
        a_kubernetes,
        "{name}: {lines:?}"
    );
    assert!(flagged(&lines, "b.md", "Kubernetes"), "{name}: {lines:?}");
    Ok(())
}

#[test]
fn a_vocabulary_a_package_names_that_no_package_holds_is_an_error() -> TestResult {
    let suite = Suite::new("package-settings-vocab-unknown");
    let root = project(
        &suite,
        "unknown",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file("pkg/.config/hakkiri.yaml", "vocab: [Nope]\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.err.contains(
            "failed pkg/.config/hakkiri.yaml: line 1: vocab[0]: `Nope` is not a vocabulary in any package"
        ),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn a_key_hakkiri_does_not_define_in_a_package_file_names_the_line_and_the_package() -> TestResult {
    let suite = Suite::new("package-settings-unknown");
    let root = project(
        &suite,
        "unknown",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            level: warning
            MinAlertLevel: warning
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("failed pkg/.config/hakkiri.yaml: line 2: unknown field `MinAlertLevel`"),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn a_rule_setting_in_a_package_file_that_names_no_rule_is_an_error() -> TestResult {
    let suite = Suite::new("package-settings-no-rule");
    let root = project(
        &suite,
        "norule",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.md':
                styles: [Team]
                Team.Nope: warning
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("failed pkg/.config/hakkiri.yaml: line 4: Team.Nope: is not a rule in any style the config loads"),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn a_package_that_lists_a_path_is_an_error() -> TestResult {
    let suite = Suite::new("package-settings-nested-path");
    let root = project(
        &suite,
        "nested",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
        packages:
          - path: ../own
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result.err.contains(
            "failed pkg/.config/hakkiri.yaml: line 2: path: is not allowed in a package's settings"
        ),
        "{}",
        result.err
    );
    Ok(())
}
