//! Vocabularies: the scenarios of the vocabularies change.
//!
//! `tests/fixtures/vocabularies` contains one package of rules and vocabularies
//! (`styles`), eight Markdown files (`text`, with `.fixture` after `.md`), and
//! five configs for each tool: `vale/<name>.ini` and `.config/<name>.yaml`.
//!
//! `vale.tsv` has one row for each alert Vale gave on the files under each
//! config.
//! A row lists the config, the file, the line, the first and last column, the
//! level, the rule, the message and the matched text.
//!
//! The rows come from Vale at `66bbb85`.
//! They were run from the fixture folder as `vale --config=vale/<name>.ini
//! --output=JSON text`.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

mod common;
#[path = "common/fixture.rs"]
mod fixture;

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use common::run;
use ctl_core::fixture::{Root, Suite};
use ctl_core::{formatdoc, indoc};
use rstest::rstest;
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

/// A file, a line, the first and last column, the level, the rule, the
/// message and the matched text.
type Row = (String, usize, usize, usize, String, String, String, String);

fn fixture() -> PathBuf {
    fixture::path("tests/fixtures/vocabularies")
}

/// Copies `from` into `root` at `to`, dropping `.fixture` from each name.
fn copy_into(root: &Root<'_>, from: &Path, to: &Path) -> TestResult {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let target = to.join(name.strip_suffix(".fixture").unwrap_or(&name));
        if entry.file_type()?.is_dir() {
            copy_into(root, &entry.path(), &target)?;
        } else {
            root.file(target, fs::read(entry.path())?);
        }
    }
    Ok(())
}

/// A scenario folder that has the fixture's styles and text.
fn project<'a>(suite: &'a Suite, name: &str) -> Result<Root<'a>, Box<dyn Error>> {
    let root = suite.scenario(name);
    copy_into(&root, &fixture().join("styles"), Path::new("styles"))?;
    root.file("styles/config/vocabularies/Docs/accept.txt", "Zebra\n");
    let padded = "  padded  ";
    root.file(
        "styles/config/vocabularies/Team/accept.txt",
        formatdoc! {"
            # a comment
            GitHub
            Node.js
            harness(?:es)?
            mea culpa
            kubectl
            zorbl
            API
            Kubernetes
            Terraform
            #nocomment
            {padded}

        "},
    );
    copy_into(&root, &fixture().join("text"), Path::new("text"))?;
    Ok(root)
}

/// The rows Vale gave under the config `name`.
fn vale_rows(name: &str) -> Result<BTreeSet<Row>, Box<dyn Error>> {
    let mut rows = BTreeSet::new();
    for line in fs::read_to_string(fixture().join("vale.tsv"))?.lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let [
            config,
            file,
            line,
            first,
            last,
            level,
            rule,
            message,
            matched,
        ] = cells[..]
        else {
            return Err(format!("a row of vale.tsv has {} cells", cells.len()).into());
        };
        if config == name {
            rows.insert((
                file.to_owned(),
                line.parse()?,
                first.parse()?,
                last.parse()?,
                level.to_owned(),
                rule.to_owned(),
                message.to_owned(),
                matched.replace("\\n", "\n"),
            ));
        }
    }
    Ok(rows)
}

/// The rows of a `check --format json` run.
fn rows_of(out: &str) -> Result<BTreeSet<Row>, Box<dyn Error>> {
    let json: Value = serde_json::from_str(out)?;
    let mut rows = BTreeSet::new();
    for alert in json["alerts"].as_array().ok_or("no alerts array")? {
        let text = |key: &str| alert[key].as_str().unwrap_or_default().to_owned();
        let number = |key: &str| {
            alert[key]
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or_default()
        };
        rows.insert((
            text("path"),
            number("line"),
            number("column"),
            number("end_column"),
            text("level"),
            text("rule"),
            text("message"),
            text("match"),
        ));
    }
    Ok(rows)
}

#[rstest]
fn every_config_gives_the_alerts_vale_gives(
    #[values("none", "top", "glob", "union", "two")] name: &str,
) -> TestResult {
    let suite = Suite::new(&format!("vocabularies-parity-{name}"));
    let root = project(&suite, "parity")?;
    copy_into(&root, &fixture().join(".config"), Path::new(".config"))?;
    let config = format!(".config/{name}.yaml");
    let result = run(
        root.path(),
        &["check", "--config", &config, "--format", "json", "text"],
        &[],
    )?;
    assert!(
        result.code == 0 || result.code == 1,
        "{name}: {}{}",
        result.out,
        result.err
    );
    let ours = rows_of(&result.out)?;
    let vale = vale_rows(name)?;
    let only_vale: Vec<_> = vale.difference(&ours).collect();
    let only_ours: Vec<_> = ours.difference(&vale).collect();
    assert!(
        only_vale.is_empty() && only_ours.is_empty(),
        "{name}: only Vale gave {only_vale:#?}, only hakkiri gave {only_ours:#?}"
    );
    Ok(())
}

/// A project with the fixture's styles, `text/a.md` containing `text`, and a
/// config that has `top` before `files`.
fn small<'a>(
    suite: &'a Suite,
    name: &str,
    top: &str,
    text: &str,
) -> Result<Root<'a>, Box<dyn Error>> {
    let root = project(suite, name)?;
    root.file(
        ".config/hakkiri.yaml",
        formatdoc!(
            "
            packages:
              - path: styles
            {top}files:
              'text/*.md': {{styles: [Team]}}
        "
        ),
    );
    root.file("text/a.md", text);
    Ok(root)
}

#[test]
fn an_unknown_vocabulary_is_an_error_on_the_key_line() -> TestResult {
    let suite = Suite::new("vocabularies-unknown");
    let root = small(&suite, "unknown", "vocab: [Nope]\n", "Fine.\n")?;
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("line 3: vocab[0]: `Nope` is not a vocabulary in any package"),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn two_packages_that_hold_one_vocabulary_are_refused() -> TestResult {
    let suite = Suite::new("vocabularies-twice");
    let root = suite.scenario("twice");
    for package in ["one", "two"] {
        root.file(
            format!("{package}/config/vocabularies/Team/accept.txt"),
            "GitHub\n",
        );
    }
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: one
              - path: two
            vocab: [Team]
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("the vocabulary `Team` is in both `one/config/vocabularies/Team` and `two/config/vocabularies/Team`"),
        "{}",
        result.err
    );
    Ok(())
}

#[test]
fn a_term_that_is_not_a_pattern_names_its_file_and_line() -> TestResult {
    let suite = Suite::new("vocabularies-pattern");
    let root = suite.scenario("pattern");
    root.file(
        "styles/config/vocabularies/Team/accept.txt",
        indoc! {"
            GitHub

            C(
        "},
    );
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            vocab: [Team]
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    insta::assert_snapshot!(result.err.trim(), @r"failed styles/config/vocabularies/Team/accept.txt: line 3: `C(` is not a pattern: the pattern `(?m)\b(?:(?-i)C()\b` does not compile: unclosed group");
    Ok(())
}

#[test]
fn the_lists_of_a_vocabulary_are_read_as_vale_reads_them() -> TestResult {
    let suite = Suite::new("vocabularies-lists");
    let root = suite.scenario("lists");
    let folder = "styles/config/vocabularies/Team";
    root.file(
        format!("{folder}/accept.txt"),
        "# a comment\n#nocomment\n  padded  \r\n\nAlpha\r\n",
    );
    root.file(format!("{folder}/sub/accept.txt"), "Beta\n");
    root.file(format!("{folder}/words.txt"), "Gamma\n");
    root.file(
        "styles/Team/Words.yml",
        indoc! {"
            extends: existence
            message: \"Remove '%s'.\"
            level: warning
            tokens: [Alpha, Beta, Gamma, padded]
        "},
    );
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            vocab: [Team]
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", "Alpha Beta Gamma padded #nocomment.\n");
    let result = run(root.path(), &["check", "--format", "json"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    let matched: Vec<String> = rows_of(&result.out)?.into_iter().map(|row| row.7).collect();
    assert_eq!(matched, ["Gamma"], "{}", result.out);
    Ok(())
}

#[test]
fn a_vocab_that_is_not_a_list_is_an_error() -> TestResult {
    let suite = Suite::new("vocabularies-word");
    let top = small(&suite, "top", "vocab: Team\n", "Fine.\n")?;
    let top_result = run(top.path(), &["check"], &[])?;
    assert_eq!(top_result.code, 2, "{}{}", top_result.out, top_result.err);
    let glob = project(&suite, "glob")?;
    glob.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              'text/*.md':
                styles: [Team]
                vocab: Team
        "},
    );
    let glob_result = run(glob.path(), &["check"], &[])?;
    assert_eq!(
        glob_result.code, 2,
        "{}{}",
        glob_result.out, glob_result.err
    );
    insta::assert_snapshot!(top_result.err.trim(), @"failed .config/hakkiri.yaml: line 3: expected a sequence, found a scalar");
    insta::assert_snapshot!(glob_result.err.trim(), @"failed .config/hakkiri.yaml: line 6: vocab: is a list of vocabulary names");
    Ok(())
}

#[rstest]
#[case::github("github", "text/a.md:1:8: warning Team.Filler: Remove 'GitHub'.")]
#[case::harness("harness", "text/a.md:1:19: warning Team.Filler: Remove 'harness'.")]
fn a_config_with_no_vocab_loads_as_before(#[case] name: &str, #[case] line: &str) -> TestResult {
    let suite = Suite::new(&format!("vocabularies-none-{name}"));
    let root = small(&suite, "none", "", "We use GitHub and harness.\n")?;
    let result = run(root.path(), &["check", "text/a.md"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    let lines = result.lines();
    assert!(lines.contains(&line), "{line} is missing from {lines:#?}");
    Ok(())
}

/// A match that contains an accepted word as a whole word with its case is held
/// back, wherever the word sits in it. Vale 3.26.0 gave the same three alerts
/// with `ProseStyle.PrepositionChain` and `Vocab = ProseStyle`, on 2026-11-14.
#[test]
fn a_match_that_holds_an_accepted_word_is_held_back() -> TestResult {
    let suite = Suite::new("vocabularies-inside");
    let root = small(
        &suite,
        "inside",
        "vocab: [Team]\n",
        indoc! {"
            Run it with the harness in a folder.

            Run it with the Harness in a folder.

            Run it with the harnessing in a folder.

            Run it with the parser in a folder.
        "},
    )?;
    root.file(
        "styles/Team/Chain.yml",
        indoc! {"
            extends: existence
            message: Chain
            level: warning
            ignorecase: true
            raw:
              - 'with the \\w+ in a folder'
        "},
    );
    let result = run(root.path(), &["check", "text/a.md"], &[])?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    let chains: Vec<&str> = result
        .lines()
        .into_iter()
        .filter(|line| line.contains("Team.Chain"))
        .collect();
    assert_eq!(
        chains,
        [
            "text/a.md:3:8: warning Team.Chain: Chain",
            "text/a.md:5:8: warning Team.Chain: Chain",
            "text/a.md:7:8: warning Team.Chain: Chain",
        ]
    );
    Ok(())
}

#[test]
fn a_bad_top_level_vocab_is_placed_on_its_own_line() -> TestResult {
    let suite = Suite::new("vocabularies-line");
    let root = project(&suite, "line")?;
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              'text/*.md':
                styles: [Team]
                vocab: [Team]
            vocab: [Team, Nope]
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("line 7: vocab[1]: `Nope` is not a vocabulary in any package"),
        "{}",
        result.err
    );
    Ok(())
}

/// The words a `spelling` rule reports in `text`, with `terms` accepted.
fn unaccepted(
    suite: &Suite,
    name: &str,
    terms: &str,
    text: &str,
) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let root = suite.scenario(name);
    root.file("styles/config/vocabularies/Team/accept.txt", terms);
    root.file(
        "styles/Team/Spell.yml",
        indoc! {"
            extends: spelling
            message: \"Did you really mean '%s'?\"
            level: error
        "},
    );
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            vocab: [Team]
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("a.md", text);
    let result = run(root.path(), &["check", "--format", "json"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    Ok(rows_of(&result.out)?.into_iter().map(|row| row.7).collect())
}

#[rstest]
#[case::flag_first(
    "flag-first",
    indoc! {"
        (?-i)blorft
        zibble|zobble
        snorp
    "}
)]
#[case::flag_last(
    "flag-last",
    indoc! {"
        snorp
        zibble|zobble
        (?-i)blorft
    "}
)]
fn each_accepted_term_matches_only_itself_in_spelling(
    #[case] name: &str,
    #[case] terms: &str,
) -> TestResult {
    let suite = Suite::new(&format!("vocabularies-grouped-{name}"));
    let text = "blorft Blorft zibble zibbled azobble zobble snorp Snorp.\n";
    let flagged = BTreeSet::from([
        "Blorft".to_owned(),
        "zibbled".to_owned(),
        "azobble".to_owned(),
    ]);
    assert_eq!(unaccepted(&suite, name, terms, text)?, flagged, "{name}");
    Ok(())
}

#[test]
fn an_unknown_vocabulary_of_a_glob_names_the_line_of_that_name() -> TestResult {
    let suite = Suite::new("vocabularies-later-name");
    let root = project(&suite, "later-name")?;
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              'text/*.md':
                styles: [Team]
                vocab:
                  - Team
                  - Nope
        "},
    );
    root.file("text/a.md", "Fine.\n");
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    assert!(
        result
            .err
            .contains("line 8: vocab: `Nope` is not a vocabulary in any package"),
        "{}",
        result.err
    );
    Ok(())
}
