//! `hakkiri check`: the scenarios of the check-command change, and the
//! project-config scenarios it makes real.
//!
//! Each test writes a project in a temporary directory, runs the binary in it,
//! and reads the exit status and the two streams.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

#[path = "check/formats.rs"]
mod formats;
#[path = "check/generated.rs"]
mod generated;
#[path = "check/ignored.rs"]
mod ignored;
#[path = "check/paths.rs"]
mod paths;
#[path = "check/walks.rs"]
mod walks;

#[path = "common/indent.rs"]
mod indent;

use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;

use ctl_core::{formatdoc, indoc};

mod common;
mod test_support;

use common::run;
use ctl_core::fixture::{Root, Suite};
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

/// A rule that warns on `very`.
const FILLER: &str = indoc! {"
        extends: existence
        message: \"Remove '%s'.\"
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

/// A config with one package and `*.md` under the style `Team`.
const CONFIG: &str = indoc! {"
    packages:
      - path: styles
    files:
      '*.md': {styles: [Team]}
"};

/// A project with the style `Team` in `styles/` and `config` as its config.
fn project<'a>(suite: &'a Suite, name: &str, config: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Team/Filler.yml", FILLER);
    root.file("styles/Team/Harsh.yml", HARSH);
    root.file("styles/Team/Hint.yml", HINT);
    root.file(".config/hakkiri.yaml", config);
    root
}

/// A config that runs `Team` on every file but the config's own.
const ALL: &str = indoc! {"
        packages:
          - path: styles
        ignore: [.config/]
        files:
          '*': {styles: [Team]}
    "};

/// A rule that finds `marker` in the nodes of `scope`, and reports `message`.
fn marker_rule(root: &Root<'_>, name: &str, scope: &str, message: &str) {
    root.file(
        format!("styles/Team/{name}.yml"),
        formatdoc!(
            "
                extends: existence
                message: \"{message}\"
                level: warning
                scope: {scope}
                tokens: [marker]
            "
        ),
    );
}

/// A config that runs `Team` on every file, with `formats`.
fn with_formats(formats: &str) -> String {
    formatdoc!(
        "
        formats:
        {formats}{ALL}"
    )
}

/// The warning for `x.cfg` when no reader reads it.
const UNKNOWN_WARNING: &str =
    "warning x.cfg: no reader reads this file, so it is not linted: map it in `formats`\n";

fn unknown<'a>(suite: &'a Suite, name: &str, config: &str) -> Root<'a> {
    let root = project(suite, name, config);
    root.file("x.cfg", "This is very good.\n");
    root.file("a.md", "Fine.\n");
    root
}

/// A config whose one glob is `docs/**`.
const DOCS_CONFIG: &str = indoc! {"
    packages:
      - path: styles
    files:
      'docs/**': {styles: [Team]}
"};

/// A project in `project/` whose one glob is `**`, beside `outside.md`.
fn nested<'a>(suite: &'a Suite, name: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("project/styles/Team/Filler.yml", FILLER);
    root.file(
        "project/.config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '**/*.md': {styles: [Team]}
        "},
    );
    root.file("project/in.md", "This is very good.\n");
    root.file("outside.md", "This is very good.\n");
    root
}

const OUTSIDE_WARNING: &str =
    "warning ../outside.md: outside the project root, so no glob matches it and it is not linted\n";

/// A config that lists only `Other`, so no glob enables `Team`.
const UNUSED_TEAM: &str = indoc! {"
    packages:
      - path: styles
    files:
      '*.md':
        styles: [Other]
"};

/// A project in a git repository: `.git` marks the root, and `.gitignore`
/// ignores `build/` and `draft.md`.
fn repository<'a>(suite: &'a Suite, name: &str, config: &str) -> Root<'a> {
    let root = project(suite, name, config);
    root.file(".git/HEAD", "ref: refs/heads/main\n");
    root.file(
        ".gitignore",
        indoc! {"
        build/
        draft.md
    "},
    );
    root.file("a.md", "This is very good.\n");
    root.file("draft.md", "This is very good.\n");
    root.file("build/b.md", "This is very good.\n");
    root
}

/// The one line of a run that lints `a.md` alone.
const ONLY_A: [&str; 2] = [
    "a.md:1:9: warning Team.Filler: Remove 'very'.",
    "1 alert in 1 file",
];

/// The lines of a run that lints `a.md`, `build/b.md` and `draft.md`.
const ALL_THREE: [&str; 4] = [
    "a.md:1:9: warning Team.Filler: Remove 'very'.",
    "build/b.md:1:9: warning Team.Filler: Remove 'very'.",
    "draft.md:1:9: warning Team.Filler: Remove 'very'.",
    "3 alerts in 3 files",
];

/// A config whose one glob is `docs/*.md`, so `README.md` has no glob.
const DOCS_ONLY: &str = indoc! {"
    packages:
      - path: styles
    files:
      'docs/*.md': {styles: [Team]}
"};

const README_WARNING: &str = "warning README.md: no glob selects it, so it is not linted\n";

fn unmatched<'a>(suite: &'a Suite, name: &str, config: &str) -> Root<'a> {
    let root = project(suite, name, config);
    root.file("README.md", "This is very good.\n");
    root.file("docs/a.md", "This is very good.\n");
    root
}

/// A linked git worktree of the project: `.git` is a file that points into the
/// `worktrees` folder of a main repository, as `git worktree add` writes it.
/// The worktree's `.gitignore` ignores `build/`, and the main repository's
/// `info/exclude` contains `exclude`. The main repository comes back with the
/// worktree, because its directory is deleted when it drops.
fn worktree<'a>(suite: &'a Suite, name: &str, exclude: &str) -> (Root<'a>, Root<'a>) {
    let main = suite.scenario(&format!("{name}-main"));
    main.file(".git/HEAD", "ref: refs/heads/main\n");
    main.file(".git/info/exclude", exclude);
    main.file(".git/worktrees/wt/gitdir", "wt/.git\n");
    main.file(".git/worktrees/wt/commondir", "../..\n");
    let gitdir = main.path().join(".git/worktrees/wt");
    let root = project(suite, name, CONFIG);
    root.file(".git", format!("gitdir: {}\n", gitdir.display()));
    root.file(".gitignore", "build/\n");
    root.file("a.md", "This is very good.\n");
    root.file("draft.md", "This is very good.\n");
    root.file("build/b.md", "This is very good.\n");
    (root, main)
}

#[test]
fn a_directory_and_a_file() -> TestResult {
    let suite = Suite::new("check-paths");
    let root = project(&suite, "paths", CONFIG);
    root.file("docs/a.md", "This is very good.\n");
    root.file("docs/sub/b.md", "This is very good.\n");
    root.file("README.md", "This is very good.\n");
    root.file("other.md", "This is very good.\n");
    let result = run(root.path(), &["check", "docs", "README.md"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "README.md:1:9: warning Team.Filler: Remove 'very'.",
            "docs/a.md:1:9: warning Team.Filler: Remove 'very'.",
            "docs/sub/b.md:1:9: warning Team.Filler: Remove 'very'.",
            "3 alerts in 3 files",
        ]
    );
    Ok(())
}

#[test]
fn no_argument_lints_the_current_directory() -> TestResult {
    let suite = Suite::new("check-cwd");
    let root = project(&suite, "cwd", CONFIG);
    root.file("a.md", "Fine.\n");
    root.file("docs/b.md", "Fine.\n");
    root.file("notes.txt", "very\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(result.lines(), ["0 alerts in 2 files"]);
    Ok(())
}

#[test]
fn folders_a_walk_leaves_alone() -> TestResult {
    let suite = Suite::new("check-skipped");
    let root = project(&suite, "skipped", CONFIG);
    root.file("node_modules/x.md", "This is very good.\n");
    root.file(".git/y.md", "This is very good.\n");
    root.file("styles/z.md", "This is very good.\n");
    root.file(".github/w.md", "This is very good.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            ".github/w.md:1:9: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn a_binary_file_is_skipped_with_no_message() -> TestResult {
    let suite = Suite::new("check-binary");
    let root = project(&suite, "binary", ALL);
    root.file("logo.png", b"\x89PNG\0very\n");
    root.file("a.md", "Fine.\n");
    let walked = run(root.path(), &["check"], &[])?;
    assert_eq!(walked.code, 0, "{}", walked.err);
    assert_eq!(walked.lines(), ["0 alerts in 1 file"]);
    assert_eq!(walked.err, "");
    let named = run(root.path(), &["check", "logo.png"], &[])?;
    assert_eq!(named.code, 0, "{}{}", named.out, named.err);
    assert_eq!(named.lines(), ["0 alerts in 0 files"]);
    assert_eq!(named.err, "");
    Ok(())
}

#[test]
fn a_file_that_is_not_utf_8_is_linted_at_the_offsets_of_its_bytes() -> TestResult {
    let suite = Suite::new("check-latin-1");
    let root = project(&suite, "latin-1", ALL);
    root.file("latin.txt", b"r\xe9sum\xe9 very\n");
    root.file("a.md", "Fine.\n");
    let walked = run(root.path(), &["check"], &[])?;
    assert_eq!(walked.code, 0, "{}{}", walked.out, walked.err);
    assert_eq!(walked.err, "");
    assert_eq!(
        walked.lines(),
        [
            "latin.txt:1:8: warning Team.Filler: Remove 'very'.",
            "1 alert in 2 files",
        ],
        "each bad byte takes one column, as in Vale"
    );
    let named = run(root.path(), &["check", "latin.txt"], &[])?;
    assert_eq!(named.code, 0, "{}{}", named.out, named.err);
    assert_eq!(named.lines().last(), Some(&"1 alert in 1 file"));
    Ok(())
}

#[test]
fn a_file_no_reader_reads_is_linted_as_plain_text() -> TestResult {
    let suite = Suite::new("check-plain");
    let root = project(&suite, "plain", ALL);
    root.file(
        "notes.txt",
        indoc! {"
            This is very good.

            A second very paragraph.
        "},
    );
    root.file("Dockerfile", "FROM very\n");
    root.file("Makefile", "# very\n");
    let walked = run(root.path(), &["check"], &[])?;
    assert_eq!(walked.code, 0, "{}", walked.err);
    assert_eq!(
        walked.lines(),
        [
            "Dockerfile:1:6: warning Team.Filler: Remove 'very'.",
            "Makefile:1:3: warning Team.Filler: Remove 'very'.",
            "notes.txt:1:9: warning Team.Filler: Remove 'very'.",
            "notes.txt:3:10: warning Team.Filler: Remove 'very'.",
            "4 alerts in 3 files",
        ]
    );
    let named = run(root.path(), &["check", "notes.txt"], &[])?;
    assert_eq!(named.code, 0, "{}", named.err);
    assert_eq!(named.lines().last(), Some(&"2 alerts in 1 file"));
    Ok(())
}

#[test]
fn a_toml_file_gives_its_comments_only() -> TestResult {
    let suite = Suite::new("check-toml-comments");
    let root = project(&suite, "toml", ALL);
    root.file("Cargo.toml", "name = \"very\" # very\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "Cargo.toml:1:17: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ],
        "the string is no prose, and the comment is"
    );
    Ok(())
}

#[test]
fn formats_read_a_script_with_no_extension_as_shell() -> TestResult {
    let suite = Suite::new("check-formats-script");
    let root = project(&suite, "script", &with_formats("  'mise-tasks/*': sh\n"));
    root.file(
        "mise-tasks/lint",
        indoc! {"
        #!/bin/sh
        # very
        echo very
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        result.lines(),
        [
            "mise-tasks/lint:2:3: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ]
    );
    Ok(())
}

#[test]
fn plain_text_is_read_as_written() -> TestResult {
    let suite = Suite::new("check-plain-literal");
    let root = project(&suite, "literal", ALL);
    root.file(
        "a.txt",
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
            "1 alert in 1 file",
        ],
        "a fence is no code in plain text"
    );
    Ok(())
}

#[test]
fn a_file_name_an_extension_and_an_interpreter() -> TestResult {
    let suite = Suite::new("check-file-language");
    let root = project(&suite, "language", ALL);
    marker_rule(&root, "Plain", "text.txt", "Text");
    marker_rule(&root, "Toml", "text.toml", "TOML");
    marker_rule(&root, "Shell", "text.shell", "Shell");
    root.file("LICENSE", "A marker.\n");
    root.file("notes.txt", "A marker.\n");
    root.file("Cargo.toml", "# A marker.\n");
    root.file("README", "A marker.\n");
    root.file(
        "bin/tool",
        indoc! {"
        #!/usr/bin/env bash
        # A marker.
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "Cargo.toml:1:5: warning Team.Toml: TOML",
            "LICENSE:1:3: warning Team.Plain: Text",
            "bin/tool:2:5: warning Team.Shell: Shell",
            "notes.txt:1:3: warning Team.Plain: Text",
            "4 alerts in 5 files",
        ],
        "LICENSE and notes.txt are Text, Cargo.toml is TOML, README has no language, and bin/tool is Shell"
    );
    Ok(())
}

#[test]
fn a_file_read_as_plain_text_by_on_unknown() -> TestResult {
    let suite = Suite::new("check-on-unknown-language");
    let root = project(&suite, "language", ALL);
    marker_rule(&root, "Plain", "text.txt", "Text");
    root.file("notes.txt", "A marker.\n");
    root.file("guide.rst", "A marker.\n");
    root.file("README", "A marker.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "notes.txt:1:3: warning Team.Plain: Text",
            "1 alert in 3 files",
        ],
        "text.txt reaches only the file whose language is Text"
    );
    Ok(())
}

#[test]
fn more_extensions_of_a_language() -> TestResult {
    let suite = Suite::new("check-more-extensions");
    let root = project(&suite, "more", ALL);
    root.file("a.mts", "// A very good start.\n");
    root.file("a.markdown", "A very good start.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "a.markdown:1:3: warning Team.Filler: Remove 'very'.",
            "a.mts:1:6: warning Team.Filler: Remove 'very'.",
            "2 alerts in 2 files",
        ],
        "a.mts reads as TypeScript, and a.markdown as Markdown"
    );
    Ok(())
}

#[test]
fn an_interpreter_picks_the_reader() -> TestResult {
    let suite = Suite::new("check-interpreter-reader");
    let root = project(&suite, "interpreter", ALL);
    root.file(
        "bin/tool",
        indoc! {"
        #!/usr/bin/env node
        // A very good start.
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", result.err);
    assert_eq!(
        result.lines(),
        [
            "bin/tool:2:6: warning Team.Filler: Remove 'very'.",
            "1 alert in 1 file",
        ],
        "bin/tool reads as JavaScript, so its comment is prose and its first line is not"
    );
    Ok(())
}

#[test]
fn formats_map_an_extension_to_a_reader() -> TestResult {
    let suite = Suite::new("check-formats-extension");
    let root = project(&suite, "extension", &with_formats("  txt: md\n"));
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
