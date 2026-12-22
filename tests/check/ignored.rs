//! The `ignore` list of the config: what it leaves out, and what a run reports
//! about the list itself.

use rstest::rstest;

use super::*;

/// A config that runs `Team` on every Markdown file, after the lines `list`.
/// The first line of `list` is line 1 of the config.
fn listing(list: &str) -> String {
    [list, CONFIG].concat()
}

/// A project whose config opens with `list` and that has each of `files`,
/// which draws one warning.
fn with_files<'a>(suite: &'a Suite, list: &str, files: &[&str]) -> Root<'a> {
    let root = project(suite, "list", &listing(list));
    for file in files {
        root.file(file, "This is very good.\n");
    }
    root
}

/// The files a run in `root` with `args` drew an alert in.
fn linted(root: &Root<'_>, args: &[&str]) -> Result<Vec<String>, Box<dyn Error>> {
    let result = run(root.path(), args, &[])?;
    Ok(result
        .lines()
        .iter()
        .filter_map(|line| line.split_once(":1:9: warning"))
        .map(|(file, _)| file.to_owned())
        .collect())
}

const PATTERN_AND_MAPPING: &str = indoc! {"
    ignore:
      - CHANGELOG.md
      - paths: [vendor/**, NOTICE.md]
        reason: Third-party text.
      - paths: drafts/
"};

const TAKEN_BACK: &str = indoc! {"
    ignore:
      - docs/*
      - '!docs/a.md'
"};

const TAKEN_BACK_FIRST: &str = indoc! {"
    on_unused_ignore: ignore
    ignore:
      - '!docs/a.md'
      - docs/*
"};

const FOLDER_IGNORED: &str = indoc! {"
    on_unused_ignore: ignore
    ignore:
      - docs/
      - '!docs/a.md'
"};

const FOLDER_TAKEN_BACK: &str = indoc! {"
    ignore:
      - /*
      - '!docs/'
"};

const ROOTED: &str = indoc! {"
    ignore:
      - /README.md
"};

#[rstest]
#[case::a_pattern_and_a_mapping(
    PATTERN_AND_MAPPING,
    &["CHANGELOG.md", "pkg/CHANGELOG.md", "vendor/x/a.md", "NOTICE.md", "drafts/a.md", "README.md"],
    &["README.md"]
)]
#[case::a_file_taken_back(TAKEN_BACK, &["docs/a.md", "docs/b.md"], &["docs/a.md"])]
#[case::the_last_match_decides(TAKEN_BACK_FIRST, &["docs/a.md", "a.md"], &["a.md"])]
#[case::a_file_in_an_ignored_folder(FOLDER_IGNORED, &["docs/a.md", "a.md"], &["a.md"])]
#[case::a_folder_taken_back(FOLDER_TAKEN_BACK, &["docs/x/a.md", "a.md"], &["docs/x/a.md"])]
#[case::a_rooted_pattern(ROOTED, &["docs/README.md", "README.md"], &["docs/README.md"])]
fn a_walk_leaves_out_what_the_list_ignores(
    #[case] list: &str,
    #[case] files: &[&str],
    #[case] want: &[&str],
) -> TestResult {
    let suite = Suite::new("check-ignore-walk");
    let root = with_files(&suite, list, files);
    assert_eq!(linted(&root, &["check"])?, want);
    Ok(())
}

#[test]
fn a_more_specific_glob_and_a_rule_level_do_not_lint_an_ignored_file() -> TestResult {
    let suite = Suite::new("check-ignore-specific");
    let config = indoc! {"
        packages:
          - path: styles
        ignore: [docs/**]
        files:
          '*.md': {styles: [Team]}
          'docs/a.md': {styles: [Team], Team.Filler: !override error}
    "};
    let root = project(&suite, "specific", config);
    root.file("docs/a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    assert_eq!(result.lines(), ["0 alerts in 0 files"]);
    Ok(())
}

const CHANGELOG_WARNING: &str =
    "warning CHANGELOG.md: the ignore pattern `CHANGELOG.md` matches it, so it is not linted\n";

#[test]
fn a_named_file_that_is_ignored_draws_one_warning_with_the_pattern() -> TestResult {
    let suite = Suite::new("check-ignore-named");
    let root = with_files(&suite, "ignore: [CHANGELOG.md]\n", &["CHANGELOG.md"]);
    let result = run(
        root.path(),
        &["check", ".", "CHANGELOG.md", "./CHANGELOG.md"],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines(), ["0 alerts in 0 files"]);
    assert_eq!(result.err, CHANGELOG_WARNING);
    Ok(())
}

#[test]
fn a_named_file_that_is_ignored_fails_the_run_under_on_unmatched_error() -> TestResult {
    let suite = Suite::new("check-ignore-named-error");
    let root = with_files(&suite, "ignore: [CHANGELOG.md]\n", &["CHANGELOG.md"]);
    let result = run(
        root.path(),
        &["check", "--on-unmatched", "error", "CHANGELOG.md"],
        &[],
    )?;
    assert_eq!(result.code, 2, "{}", result.err);
    insta::assert_snapshot!(result.out.trim(), @"
    failed CHANGELOG.md: the ignore pattern `CHANGELOG.md` matches it, so it is not linted
    0 alerts in 0 files
    ");
    Ok(())
}

/// A list whose lines 3 and 5 match no file.
const UNUSED: &str = indoc! {"
    ignore:
      - CHANGELOG.md
      - old/**
      - paths:
          - gone.md
          - docs/**
"};

const UNUSED_WARNINGS: &str = indoc! {"
    warning .config/hakkiri.yaml: line 3: ignore: `old/**` decides no file, so remove it
    warning .config/hakkiri.yaml: line 5: ignore: `gone.md` decides no file, so remove it
"};

const UNUSED_FILES: [&str; 3] = ["CHANGELOG.md", "docs/a.md", "a.md"];

#[test]
fn a_full_walk_reports_each_unused_pattern_with_its_line() -> TestResult {
    let suite = Suite::new("check-ignore-unused");
    let root = with_files(&suite, UNUSED, &UNUSED_FILES);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.err, UNUSED_WARNINGS);
    Ok(())
}

#[test]
fn a_run_on_given_paths_reports_no_unused_pattern() -> TestResult {
    let suite = Suite::new("check-ignore-unused-paths");
    let root = with_files(&suite, UNUSED, &UNUSED_FILES);
    let result = run(root.path(), &["check", "docs", "a.md"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.err, "");
    Ok(())
}

#[test]
fn the_flag_then_the_variable_then_the_config_decide_on_unused_ignore() -> TestResult {
    let suite = Suite::new("check-ignore-unused-order");
    let list = formatdoc!(
        "
        on_unused_ignore: error
        {UNUSED}"
    );
    let root = with_files(&suite, &list, &UNUSED_FILES);
    let config = run(root.path(), &["check"], &[])?;
    assert_eq!(config.code, 2, "{}", config.err);
    insta::assert_snapshot!(config.out.trim(), @"
    a.md:1:9: warning Team.Filler: Remove 'very'.
    failed .config/hakkiri.yaml: line 4: ignore: `old/**` decides no file, so remove it
    failed .config/hakkiri.yaml: line 6: ignore: `gone.md` decides no file, so remove it
    1 alert in 1 file
    ");
    let ignore = [("HAKKIRI_ON_UNUSED_IGNORE", "ignore")];
    let variable = run(root.path(), &["check"], &ignore)?;
    assert_eq!((variable.code, variable.err.as_str()), (0, ""));
    let flag = run(
        root.path(),
        &["check", "--on-unused-ignore", "error"],
        &ignore,
    )?;
    assert_eq!(flag.code, 2, "the flag beats the variable");
    Ok(())
}

#[test]
fn a_pattern_a_later_one_overrules_is_unused() -> TestResult {
    let suite = Suite::new("check-ignore-overruled");
    let list = indoc! {"
        ignore:
          - docs/a.md
          - docs/**
    "};
    let root = with_files(&suite, list, &["docs/a.md"]);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.err,
        "warning .config/hakkiri.yaml: line 2: ignore: `docs/a.md` decides no file, so remove it\n"
    );
    Ok(())
}

#[test]
fn a_pattern_for_files_git_ignores_says_so() -> TestResult {
    let suite = Suite::new("check-ignore-behind-git");
    let list = indoc! {"
        ignore:
          - build/**
          - gone.md
          - node_modules/**
          - '*.log'
    "};
    let root = repository(&suite, "behind-git", &listing(list));
    root.file("node_modules/a.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.lines(), ONLY_A);
    insta::assert_snapshot!(result.err.trim(), @"
    warning .config/hakkiri.yaml: line 2: ignore: `build/**` decides no file, because git already ignores what it matches, so remove it
    warning .config/hakkiri.yaml: line 3: ignore: `gone.md` decides no file, so remove it
    warning .config/hakkiri.yaml: line 4: ignore: `node_modules/**` decides no file, so remove it
    warning .config/hakkiri.yaml: line 5: ignore: `*.log` decides no file, so remove it
    ");
    let read = run(
        root.path(),
        &["check", "--no-gitignore", "build", "draft.md"],
        &[],
    )?;
    assert_eq!(
        read.lines(),
        [
            "draft.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[rstest]
#[case::a_folder("docs/", "!docs/a.md", "docs")]
#[case::a_wildcard_in_the_folder("docs", "!/docs/*.md", "docs")]
#[case::a_deeper_folder("docs/**", "!docs/x/b.md", "docs/x")]
fn a_pattern_that_takes_back_from_an_ignored_folder_shows_the_form_that_works(
    #[case] ignored: &str,
    #[case] back: &str,
    #[case] folder: &str,
) -> TestResult {
    let suite = Suite::new("check-ignore-folder");
    let list = format!("ignore: ['{ignored}', '{back}']\n");
    let root = with_files(&suite, &list, &["docs/a.md", "docs/x/b.md"]);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.lines(), ["0 alerts in 0 files"]);
    assert_eq!(
        result.err,
        format!(
            "warning .config/hakkiri.yaml: line 1: ignore: `{back}` decides no file, because `{ignored}` ignores the folder `{folder}`: ignore its files with `{folder}/*` instead, or remove it\n"
        )
    );
    Ok(())
}

/// The cause a message gives for a pattern whose files git ignores.
const BEHIND_GIT: &str = ", because git already ignores what it matches";

#[rstest]
#[case::from_the_root("/build/**", BEHIND_GIT)]
#[case::a_folder("build/", BEHIND_GIT)]
#[case::taken_back("!build/b.md", BEHIND_GIT)]
#[case::a_name_in_a_deeper_folder("b.md", "")]
fn git_is_the_cause_at_the_path_a_pattern_spells_out(
    #[case] pattern: &str,
    #[case] cause: &str,
) -> TestResult {
    let suite = Suite::new("check-ignore-spelled");
    let root = repository(
        &suite,
        "spelled",
        &listing(&format!("ignore: ['{pattern}']\n")),
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.err,
        format!(
            "warning .config/hakkiri.yaml: line 1: ignore: `{pattern}` decides no file{cause}, so remove it\n"
        )
    );
    Ok(())
}

/// A list whose entries on lines 2 and 5 have no reason.
const REASONS: &str = indoc! {"
    ignore:
      - docs/*
      - paths: vendor/**
        reason: Third-party text.
      - paths: [a.md, b.md]
        reason: ' '
      - '!docs/a.md'
"};

const REASON_FILES: [&str; 5] = ["docs/a.md", "docs/c.md", "vendor/a.txt", "a.md", "b.md"];

const REASON_MESSAGES: [&str; 2] = [
    ".config/hakkiri.yaml: line 2: ignore: the entry for `docs/*` has no `reason`",
    ".config/hakkiri.yaml: line 5: ignore: the entry for `a.md, b.md` has no `reason`",
];

#[test]
fn an_entry_with_no_reason_draws_nothing_by_default() -> TestResult {
    let suite = Suite::new("check-ignore-reason-default");
    let root = with_files(&suite, REASONS, &REASON_FILES);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!((result.code, result.err.as_str()), (0, ""));
    Ok(())
}

#[test]
fn an_entry_with_no_reason_draws_a_warning_or_a_failure() -> TestResult {
    let suite = Suite::new("check-ignore-reason-levels");
    let root = with_files(&suite, REASONS, &REASON_FILES);
    let warned = run(root.path(), &["check", "--on-missing-reason", "warn"], &[])?;
    assert_eq!(warned.code, 0, "{}", warned.out);
    let warnings: Vec<&str> = warned
        .err
        .lines()
        .filter_map(|line| line.strip_prefix("warning "))
        .collect();
    assert_eq!(warnings, REASON_MESSAGES);
    let failed = run(root.path(), &["check", "--on-missing-reason", "error"], &[])?;
    assert_eq!(failed.code, 2, "{}", failed.err);
    let failures: Vec<&str> = failed
        .out
        .lines()
        .filter_map(|line| line.strip_prefix("failed "))
        .collect();
    assert_eq!(failures, REASON_MESSAGES);
    Ok(())
}

#[test]
fn the_flag_then_the_variable_then_the_config_decide_on_missing_reason() -> TestResult {
    let suite = Suite::new("check-ignore-reason-order");
    let list = indoc! {"
        on_missing_reason: error
        ignore: [a.md]
    "};
    let root = with_files(&suite, list, &["a.md"]);
    let config = run(root.path(), &["check"], &[])?;
    assert_eq!(config.code, 2, "{}", config.err);
    let ignore = [("HAKKIRI_ON_MISSING_REASON", "ignore")];
    let variable = run(root.path(), &["check"], &ignore)?;
    assert_eq!((variable.code, variable.err.as_str()), (0, ""));
    let flag = run(
        root.path(),
        &["check", "--on-missing-reason", "warn"],
        &ignore,
    )?;
    assert_eq!(flag.code, 0, "{}", flag.out);
    assert_eq!(
        flag.err,
        "warning .config/hakkiri.yaml: line 2: ignore: the entry for `a.md` has no `reason`\n"
    );
    Ok(())
}

const UNKNOWN_KEY: &str = indoc! {"
    ignore:
      - paths: a.md
        why: Generated.
"};

const COMMENT: &str = indoc! {"
    ignore:
      - '#a.md'
"};

const NO_PATTERN: &str = indoc! {"
    ignore:
      - a.md
      - '!'
"};

const NO_PATHS: &str = indoc! {"
    ignore:
      - paths: []
"};

const NOT_A_GLOB: &str = indoc! {"
    ignore:
      - paths:
          - a.md
          - '{a'
"};

const NOT_TEXT: &str = indoc! {"
    ignore:
      - 12
"};

const UNKNOWN_WORD: &str = "on_unused_ignore: loud\n";

#[rstest]
#[case::an_unknown_key(UNKNOWN_KEY, "line 3: unknown field `why`")]
#[case::a_comment(COMMENT, "line 2: ignore: `#a.md` is a comment to git")]
#[case::no_pattern(NO_PATTERN, "line 3: ignore: `!` has no pattern")]
#[case::no_paths(NO_PATHS, "line 2: ignore: `paths` lists no pattern")]
#[case::not_a_glob(NOT_A_GLOB, "line 4: ignore: is not a pattern: ")]
#[case::not_text(
    NOT_TEXT,
    "line 2: expected a pattern, or a mapping with `paths` and `reason`"
)]
#[case::an_unknown_word(UNKNOWN_WORD, "line 1: unknown variant `loud`")]
fn a_wrong_entry_is_refused_on_its_line(#[case] list: &str, #[case] want: &str) -> TestResult {
    let suite = Suite::new("check-ignore-wrong");
    let root = with_files(&suite, list, &["a.md"]);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", result.out);
    let want = format!("failed .config/hakkiri.yaml: {want}");
    assert!(result.err.contains(&want), "{}", result.err);
    Ok(())
}

#[test]
fn a_case_that_an_ignore_pattern_matches_gets_no_alerts() -> TestResult {
    let suite = Suite::new("check-ignore-case");
    let root = with_files(&suite, "ignore: [input.md]\n", &[]);
    root.file(
        "test/a.test.yml",
        indoc! {"
            - name: an ignored input
              input: This is very good.
              want: ''
        "},
    );
    let result = run(root.path(), &["test", "test"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    Ok(())
}

#[test]
fn an_empty_styles_list_is_refused_with_its_replacement() -> TestResult {
    let suite = Suite::new("check-empty-styles");
    let root = project(
        &suite,
        "empty",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Team]}
              CHANGELOG.md: {styles: []}
              'docs/**': {styles: !override []}
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", result.out);
    insta::assert_snapshot!(result.err.trim(), @"
    failed .config/hakkiri.yaml: line 5: styles: is empty: to skip these files, list `CHANGELOG.md` under `ignore`
    failed .config/hakkiri.yaml: line 6: styles: is empty: to skip these files, list `docs/**` under `ignore`
    ");
    Ok(())
}
