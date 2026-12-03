//! The text of HTML blocks against Vale: the alerts of an `existence` rule for
//! each scope, over Markdown files that have HTML blocks.
//!
//! `tests/fixtures/html-block/rules` has the rules, and `inputs` has the
//! Markdown files with `.fixture` after `.md`.
//!
//! `vale.tsv` has one row for each alert Vale gave: the rule, the file, the
//! line, the first and last column, and the matched text.
//! The rows come from Vale at `66bbb85` run on the inputs with the rules as one
//! style.
//!
//! A `dump-` rule matches the whole text of a block, which shows how the block
//! reads.
//! Vale places such an alert where it finds the words of the text in the file.
//! Not every text is in the file: one with a masked word, a decoded reference
//! or a joined tag is not.
//!
//! So the test compares the file and the text of a `dump-` alert, not its
//! place. In the text, a line feed or a tab is written `\n` or `\t`, as `jq`
//! writes it.
//!
//! `departures.tsv` has one row for each alert that only one side gave, led by
//! `vale` or `hakkiri`.
//! The `html-block-text` change records each in the `vale-differences` spec.
//! The test fails on any difference that file does not list, and on any row of
//! it whose alert both sides now give.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::{fs, slice};

use hakkiri::engine::lint;
use hakkiri::rule::Rule;
use hakkiri::{Language, parse};

type TestResult = Result<(), Box<dyn Error>>;

/// A rule, a file, a line, the first and last column, and the matched text.
type Row = (String, String, usize, usize, usize, String);

/// The row for an alert, with the place of a `dump-` alert left out.
fn alert_row(rule: &str, file: &str, place: (usize, usize, usize), matched: &str) -> Row {
    let (line, first, last) = if rule.starts_with("Scope.dump-") {
        (0, 0, 0)
    } else {
        place
    };
    (
        rule.to_owned(),
        file.to_owned(),
        line,
        first,
        last,
        matched.to_owned(),
    )
}

fn row(cells: &[&str]) -> Result<Row, Box<dyn Error>> {
    let [rule, file, line, first, last, matched] = cells else {
        return Err(format!("a row has not six columns: {cells:?}").into());
    };
    Ok(alert_row(
        rule,
        file,
        (line.parse()?, first.parse()?, last.parse()?),
        matched,
    ))
}

/// `text` as `jq` writes it in a tab-separated row.
fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn files_in(dir: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut files: Vec<_> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    files.sort();
    Ok(files)
}

fn name_of(path: &Path) -> Result<&str, Box<dyn Error>> {
    Ok(path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("a file has no name")?)
}

#[test]
fn html_block_text_reads_as_vale_does_but_where_decided() -> TestResult {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/html-block");
    let mut vale: BTreeSet<Row> = BTreeSet::new();
    for line in fs::read_to_string(root.join("vale.tsv"))?.lines() {
        vale.insert(row(&line.split('\t').collect::<Vec<&str>>())?);
    }
    let inputs = files_in(&root.join("inputs"))?;
    let mut hakkiri: BTreeSet<Row> = BTreeSet::new();
    for file in files_in(&root.join("rules"))? {
        let stem = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or("a rule file has no name")?;
        let name = format!("Scope.{stem}");
        let text = fs::read_to_string(&file)?;
        let rule = Rule::from_text(&name, name_of(&file)?, &text)?;
        for input in &inputs {
            let source = fs::read_to_string(input)?;
            let tree = parse(Language::Markdown, &source)?;
            for alert in lint(
                slice::from_ref(&rule),
                &tree,
                &source,
                tree.language.langdex().as_slice(),
            )? {
                hakkiri.insert(alert_row(
                    &name,
                    name_of(input)?.trim_end_matches(".fixture"),
                    (alert.line, alert.first_column, alert.last_column),
                    &escaped(&alert.matched),
                ));
            }
        }
    }
    let mut found = Vec::new();
    for only in vale.difference(&hakkiri) {
        found.push(format!("vale\t{}", tsv(only)));
    }
    for only in hakkiri.difference(&vale) {
        found.push(format!("hakkiri\t{}", tsv(only)));
    }
    let listed: Vec<String> = fs::read_to_string(root.join("departures.tsv"))?
        .lines()
        .map(str::to_owned)
        .collect();
    assert!(
        found == listed,
        // ast-grep-ignore: no-escaped-newline (TODO(`HKR-081`))
        "the differences from Vale changed; the list now reads:\n{}",
        found.join("\n")
    );
    Ok(())
}

fn tsv(row: &Row) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}",
        row.0, row.1, row.2, row.3, row.4, row.5
    )
}
