//! The built-in rule `Vale.Spelling`: the scenarios of the vale-spelling
//! change.
//!
//! `tests/fixtures/vale-spelling` has three packages, three Markdown files,
//! one Rust file and one config for each tool and scenario.
//! The packages are:
//!
//! - `plain`, with a vocabulary `Team`
//! - `lists`, with word lists under `config/ignore`
//! - `dicts`, with a dictionary under `config/dictionaries`
//!
//! The files are in `text`, with `.fixture` after the extension.
//! The configs are `vale/<name>.ini` and `.config/<name>.yaml`.
//!
//! `vale.tsv` has one row for each alert Vale gave on the files under each
//! config.
//! A row has the config, the file, the line, the first and last column, the
//! level, the rule, the message and the matched text.
//! A line feed is written `\n` and a tab `\t`.
//!
//! The rows come from Vale at `66bbb85`, run from the fixture folder as `vale
//! --config=vale/<name>.ini --output=JSON text`.
//! `Vale.Repetition` is turned off in those runs.
//! `tests/builtin_repetition.rs` compares it.
//!
//! `departures.tsv` has one row for each alert that only one side gave, led by
//! the config and `vale` or `hakkiri`.
//! The test fails on any difference that file does not list.
//! It also fails on a row that lists a difference that has gone.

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
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use common::run;
use ctl_core::fixture::{Root, Suite};
use ctl_core::{formatdoc, indoc};
use rstest::rstest;
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

/// The rows of one table, each led by its first cell, with the rest after it.
type Table = Vec<(String, Vec<String>)>;

/// A file, a line, the first and last column, the level, the rule, the
/// message and the matched text.
type Row = (String, usize, usize, usize, String, String, String, String);

fn fixture() -> PathBuf {
    fixture::path("tests/fixtures/vale-spelling")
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

/// A scenario folder that has the fixture's packages, text and configs.
fn project<'a>(suite: &'a Suite, name: &str) -> Result<Root<'a>, Box<dyn Error>> {
    let root = suite.scenario(name);
    for folder in ["plain", "lists", "dicts", "text", ".config"] {
        copy_into(&root, &fixture().join(folder), Path::new(folder))?;
    }
    root.file(
        "plain/config/vocabularies/Team/accept.txt",
        indoc! {"
            xyz
            [Hh]akkiri
            mea culpa
        "},
    );
    root.file("plain/config/vocabularies/Team/reject.txt", "foxs\n");
    root.file(
        "lists/config/ignore/words.txt",
        indoc! {"
            blorft
            # a comment
            \u{54}eh

            hakkiri
        "},
    );
    root.file("lists/config/ignore/sub/more.txt", "foxs\n");
    Ok(root)
}

/// The names of the configs of the fixture, in order.
fn configs() -> Result<Vec<String>, Box<dyn Error>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(fixture().join(".config"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        names.push(name.trim_end_matches(".yaml").to_owned());
    }
    names.sort();
    Ok(names)
}

/// The rows of one file of the fixture, led by a config name, by config.
fn table(file: &str) -> Result<Table, Box<dyn Error>> {
    let mut rows = Vec::new();
    for line in fs::read_to_string(fixture().join(file))?.lines() {
        let mut cells: Vec<String> = line.split('\t').map(str::to_owned).collect();
        let lead = cells.remove(0);
        rows.push((lead, cells));
    }
    Ok(rows)
}

fn row_of(cells: &[String]) -> Result<Row, Box<dyn Error>> {
    let [file, line, first, last, level, rule, message, matched] = cells else {
        return Err(format!("a row has {} cells: {cells:?}", cells.len()).into());
    };
    Ok((
        file.clone(),
        line.parse()?,
        first.parse()?,
        last.parse()?,
        level.clone(),
        rule.clone(),
        message.clone(),
        matched.replace("\\n", "\n").replace("\\t", "\t"),
    ))
}

/// The rows of a `check --format json` run, whose matches all end on the line
/// they start on.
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
        assert_eq!(
            number("line"),
            number("end_line"),
            "a match over two lines needs its last column mapped: {alert}"
        );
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

#[test]
fn every_config_gives_the_alerts_vale_gives() -> TestResult {
    let suite = Suite::new("vale-spelling-parity");
    let root = project(&suite, "parity")?;
    let vale = table("vale.tsv")?;
    let departures = table("departures.tsv")?;
    let names = configs()?;
    let recorded: BTreeSet<&str> = vale.iter().map(|(name, _)| name.as_str()).collect();
    let known: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    assert!(
        recorded.is_subset(&known),
        "vale.tsv holds a config that .config does not: {recorded:?}"
    );
    let mut failed = Vec::new();
    for name in &names {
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
        let theirs = vale
            .iter()
            .filter(|(config, _)| config == name)
            .map(|(_, cells)| row_of(cells))
            .collect::<Result<BTreeSet<Row>, _>>()?;
        let listed = |side: &str| -> Result<BTreeSet<Row>, Box<dyn Error>> {
            departures
                .iter()
                .filter(|(lead, cells)| lead == name && cells.first().is_some_and(|s| s == side))
                .map(|(_, cells)| row_of(&cells[1..]))
                .collect()
        };
        let (only_vale, only_ours) = (listed("vale")?, listed("hakkiri")?);
        let got_vale: BTreeSet<Row> = theirs.difference(&ours).cloned().collect();
        let got_ours: BTreeSet<Row> = ours.difference(&theirs).cloned().collect();
        if got_vale != only_vale || got_ours != only_ours {
            failed.push(format!(
                "{name}: only Vale gave {got_vale:#?}, listed {only_vale:#?}; \
                 only hakkiri gave {got_ours:#?}, listed {only_ours:#?}"
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    Ok(())
}

#[test]
fn the_pretty_output_names_the_rule_and_its_message() -> TestResult {
    let suite = Suite::new("vale-spelling-pretty");
    let root = project(&suite, "pretty")?;
    let result = run(
        root.path(),
        &["check", "--config", ".config/default.yaml", "text/prose.md"],
        &[],
    )?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    insta::assert_snapshot!(result.lines().join("\n"));
    Ok(())
}

/// The words that a `check` of `config` under `files` reports as misspelt.
fn misspelt(
    root: &Root<'_>,
    config: &str,
    files: &str,
) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let result = run(
        root.path(),
        &["check", "--config", config, "--format", "json", files],
        &[],
    )?;
    assert!(
        result.code == 0 || result.code == 1,
        "{}{}",
        result.out,
        result.err
    );
    Ok(rows_of(&result.out)?
        .into_iter()
        .filter(|row| row.5 == "Vale.Spelling")
        .map(|row| row.7)
        .collect())
}

#[derive(Clone, Copy)]
enum SpellingExpectation {
    Ignored,
    Reported,
}

#[rstest]
#[case::blorft("blorft", SpellingExpectation::Ignored)]
#[case::xyz("xyz", SpellingExpectation::Ignored)]
#[case::foxs("foxs", SpellingExpectation::Ignored)]
#[case::hakkiri_lower("hakkiri", SpellingExpectation::Ignored)]
#[case::hakkiri_title("Hakkiri", SpellingExpectation::Ignored)]
#[case::vsphere("vSphere", SpellingExpectation::Reported)]
fn each_package_adds_its_dictionaries_and_word_lists(
    #[case] word: &str,
    #[case] expected: SpellingExpectation,
) -> TestResult {
    let suite = Suite::new(&format!("vale-spelling-packages-{word}"));
    let root = project(&suite, "packages")?;
    root.file(
        ".config/both.yaml",
        indoc! {"
            packages:
              - path: lists
              - path: dicts
            files:
              \"text/*.md\":
                styles: [Vale]
                Vale.Repetition: off
        "},
    );
    let words = misspelt(&root, ".config/both.yaml", "text/prose.md")?;
    match expected {
        SpellingExpectation::Ignored => {
            assert!(!words.contains(word), "{word} was reported: {words:?}");
        }
        SpellingExpectation::Reported => {
            assert!(words.contains(word), "{word} was not reported: {words:?}");
        }
    }
    Ok(())
}

#[rstest]
#[case::blorft("blorft", SpellingExpectation::Reported)]
#[case::vsphere("vSphere", SpellingExpectation::Reported)]
#[case::foxs("foxs", SpellingExpectation::Reported)]
#[case::hakkiri("hakkiri", SpellingExpectation::Reported)]
#[case::xyz("xyz", SpellingExpectation::Reported)]
#[case::quick("quick", SpellingExpectation::Ignored)]
fn a_project_with_no_package_uses_the_built_in_dictionary_alone(
    #[case] word: &str,
    #[case] expected: SpellingExpectation,
) -> TestResult {
    let suite = Suite::new(&format!("vale-spelling-none-{word}"));
    let root = project(&suite, "none")?;
    root.file(
        ".config/none.yaml",
        indoc! {"
            files:
              \"text/*.md\":
                styles: [Vale]
                Vale.Repetition: off
        "},
    );
    let words = misspelt(&root, ".config/none.yaml", "text/prose.md")?;
    match expected {
        SpellingExpectation::Ignored => {
            assert!(!words.contains(word), "{word} was reported: {words:?}");
        }
        SpellingExpectation::Reported => {
            assert!(words.contains(word), "{word} was not reported: {words:?}");
        }
    }
    Ok(())
}

#[test]
fn a_dictionary_no_package_holds_is_an_error_on_the_line_of_the_parameter() -> TestResult {
    let suite = Suite::new("vale-spelling-fault");
    let root = project(&suite, "fault")?;
    root.file(
        ".config/fault.yaml",
        indoc! {"
            packages:
              - path: dicts
            files:
              \"text/*.md\":
                styles: [Vale]
                params:
                  Vale.Spelling:
                    dictionaries: nope
        "},
    );
    let result = run(
        root.path(),
        &["check", "--config", ".config/fault.yaml", "text/prose.md"],
        &[],
    )?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    let shown = format!("{}{}", result.out, result.err);
    assert!(
        shown.contains(".config/fault.yaml: line 8: dictionaries: rule `Vale.Spelling`: dictionary `nope`: `nope.aff` is not in `config/dictionaries`"),
        "{shown}"
    );
    Ok(())
}

/// A project whose package `pack` has the style `Team` and a dictionary with
/// no affix file, and whose config lists `styles` for the Markdown files.
fn stray_dictionary<'a>(suite: &'a Suite, name: &str, styles: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file(
        "pack/Team/Bad.yml",
        indoc! {"
            extends: existence
            message: \"Avoid '%s'.\"
            level: warning
            tokens: [blorft]
        "},
    );
    root.file(
        "pack/config/dictionaries/stray.dic",
        indoc! {"
        1
        blorft
    "},
    );
    root.file("text/plain.md", "A short plain line.\n");
    root.file(
        ".config/stray.yaml",
        formatdoc!(
            "
            packages:
              - path: pack
            files:
              \"text/*.md\":
                styles: [{styles}]
        "
        ),
    );
    root
}

#[test]
fn a_dictionary_with_no_affix_file_fails_no_run_that_does_not_spell() -> TestResult {
    let suite = Suite::new("vale-spelling-stray-unused");
    let root = stray_dictionary(&suite, "unused", "Team");
    let result = run(
        root.path(),
        &["check", "--config", ".config/stray.yaml", "text/plain.md"],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}{}", result.out, result.err);
    Ok(())
}

#[test]
fn a_dictionary_with_no_affix_file_fails_a_run_that_lists_the_style_vale() -> TestResult {
    let suite = Suite::new("vale-spelling-stray-used");
    let root = stray_dictionary(&suite, "used", "Vale");
    let result = run(
        root.path(),
        &["check", "--config", ".config/stray.yaml", "text/plain.md"],
        &[],
    )?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    let shown = format!("{}{}", result.out, result.err);
    assert!(
        shown.contains("`stray.aff` is not in `config/dictionaries`"),
        "{shown}"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_word_list_link_that_reaches_outside_the_package_is_refused() -> TestResult {
    let suite = Suite::new("vale-spelling-link");
    let root = suite.scenario("link");
    root.file("outside/words.txt", "xyz\n");
    root.file(
        "pack/Team/Bad.yml",
        indoc! {"
            extends: existence
            message: \"Avoid '%s'.\"
            level: warning
            tokens: [blorft]
        "},
    );
    root.file("pack/config/ignore/own.txt", "foxs\n");
    root.file("text/plain.md", "A short plain line.\n");
    root.file(
        ".config/link.yaml",
        indoc! {"
            packages:
              - path: pack
            files:
              \"text/*.md\":
                styles: [Vale]
        "},
    );
    symlink(
        "../../../outside",
        root.path().join("pack/config/ignore/out"),
    )?;
    let result = run(
        root.path(),
        &["check", "--config", ".config/link.yaml", "text/plain.md"],
        &[],
    )?;
    assert_eq!(result.code, 2, "{}{}", result.out, result.err);
    let shown = format!("{}{}", result.out, result.err);
    assert!(
        shown.contains("`config/ignore/out` leaves the package"),
        "{shown}"
    );
    Ok(())
}
