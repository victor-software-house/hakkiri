//! Comment controls: the scenarios of the comment-controls change.
//!
//! `tests/fixtures/comment-controls` has these files:
//!
//! - one package of twelve rules (`styles`)
//! - 23 Markdown files and one MDX file (`text`, with `.fixture` after the
//!   extension)
//! - two Markdown files where Vale places a comment wrongly (`differences`)
//! - one config for each tool: `vale/all.ini` and `.config/all.yaml`
//!
//! Each paragraph of a file has `very`, `really` and `good`.
//! The rules flag them by scope (text, sentence, paragraph, heading, table,
//! link, emphasis, strong and raw).
//! So the alerts that a comment leaves show which of them it turned off.
//!
//! `vale.tsv` has one row for each alert Vale gave on the files.
//! A row lists the config, the file, the line, the first and last column, the
//! level, the rule, the message and the matched text.
//! The rows come from Vale at `66bbb85`, run from the fixture folder as
//! `vale --config=vale/all.ini --output=JSON text differences`.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use ctl_core::fixture::{Root, Suite};
use ctl_core::{formatdoc, indoc};
use serde_json::Value;

use crate::common::{Run, fixture, run};

type TestResult = Result<(), Box<dyn Error>>;

/// A file, a line, the first and last column, the level, the rule, the
/// message and the matched text.
type Row = (String, usize, usize, usize, String, String, String, String);

fn fixture() -> PathBuf {
    fixture::path("tests/fixtures/comment-controls")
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

/// The rows Vale gave for the files below the folder `folder`.
fn vale_rows(folder: &str) -> Result<BTreeSet<Row>, Box<dyn Error>> {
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
        if config == "all" && file.starts_with(folder) {
            let matched = matched.replace("\\n", "\n");
            let last = if matched.contains('\n') { 0 } else { last.parse()? };
            rows.insert((
                file.to_owned(),
                line.parse()?,
                first.parse()?,
                last,
                level.to_owned(),
                rule.to_owned(),
                message.to_owned(),
                matched,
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
        let matched = text("match");
        let last = if matched.contains('\n') { 0 } else { number("end_column") };
        rows.insert((
            text("path"),
            number("line"),
            number("column"),
            last,
            text("level"),
            text("rule"),
            text("message"),
            matched,
        ));
    }
    Ok(rows)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum CommentSyntax {
    Vale,
    Hakkiri,
}

/// The fixture in a scenario folder, with the Vale comments written as hakkiri
/// comments when `syntax` is [`CommentSyntax::Hakkiri`].
fn project<'a>(
    suite: &'a Suite,
    name: &str,
    syntax: CommentSyntax,
) -> Result<Root<'a>, Box<dyn Error>> {
    let root = suite.scenario(name);
    copy_into(&root, &fixture().join("styles"), Path::new("styles"))?;
    copy_into(&root, &fixture().join(".config"), Path::new(".config"))?;
    copy_into(
        &root,
        &fixture().join("differences"),
        Path::new("differences"),
    )?;
    match syntax {
        CommentSyntax::Hakkiri => {
            for entry in fs::read_dir(fixture().join("text"))? {
                let entry = entry?;
                let file = entry.file_name().to_string_lossy().into_owned();
                // The matches of a rule and the list of styles have no hakkiri
                // form.
                if file.starts_with("c6.") {
                    continue;
                }
                let written = fs::read_to_string(entry.path())?;
                root.file(
                    Path::new("text").join(file.trim_end_matches(".fixture")),
                    hakkiri_form(&written),
                );
            }
        }
        CommentSyntax::Vale => {
            copy_into(&root, &fixture().join("text"), Path::new("text"))?;
        }
    }
    Ok(root)
}

/// `text` with each comment that Vale reads written as hakkiri writes it.
/// A Markdown file uses the HTML form, and an MDX file the `{/* */}` form.
fn hakkiri_form(text: &str) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| {
            let mut line = line.to_owned();
            for (open, close) in [("<!-- ", " -->"), ("{/* ", " */}")] {
                for word in ["off", "on"] {
                    line = line.replace(
                        &format!("{open}vale {word}{close}"),
                        &format!("{open}hakkiri {word}{close}"),
                    );
                }
                for (word, ours) in [
                    (" = NO", ": off"),
                    (" = YES", ": on"),
                    (" = off", ": off"),
                    (" = on", ": on"),
                ] {
                    let start = format!("{open}vale ");
                    let end = format!("{word}{close}");
                    if line.starts_with(&start) && line.ends_with(&end) && !line.contains('[') {
                        let key = &line[start.len()..line.len() - end.len()];
                        line = format!("{open}hakkiri {key}{ours}{close}");
                    }
                }
            }
            line
        })
        .collect();
    lines.push(String::new());
    lines.join("\n")
}

#[test]
fn every_file_gives_the_alerts_vale_gives() -> TestResult {
    let suite = Suite::new("comment-controls-parity");
    let root = project(&suite, "parity", CommentSyntax::Vale)?;
    let result = run(
        root.path(),
        &[
            "check",
            "--config",
            ".config/all.yaml",
            "--format",
            "json",
            "text",
        ],
        &[],
    )?;
    assert!(
        result.code == 0 || result.code == 1,
        "{}{}",
        result.out,
        result.err
    );
    let ours = rows_of(&result.out)?;
    let vale = vale_rows("text/")?;
    let only_vale: Vec<_> = vale.difference(&ours).collect();
    let only_ours: Vec<_> = ours.difference(&vale).collect();
    assert!(
        only_vale.is_empty() && only_ours.is_empty(),
        "only Vale gave {only_vale:#?}, only hakkiri gave {only_ours:#?}"
    );
    Ok(())
}

/// The row of an alert for a fixture rule.
/// Its message is the rule's name, a space and the matched text in quotes.
fn row(file: &str, line: usize, (first, last): (usize, usize), rule: &str, matched: &str) -> Row {
    let name = rule.rsplit('.').next().unwrap_or(rule);
    (
        file.to_owned(),
        line,
        first,
        last,
        "warning".to_owned(),
        rule.to_owned(),
        format!("{name} '{matched}'"),
        matched.to_owned(),
    )
}

/// The line, the rule and the matched text of each alert, with a repeat kept.
fn spots(rows: &BTreeSet<Row>) -> Vec<(String, usize, String, String)> {
    rows.iter()
        .map(|(file, line, _, _, _, rule, _, matched)| {
            (file.clone(), *line, rule.clone(), matched.clone())
        })
        .collect()
}

#[test]
fn hakkiri_comments_reach_as_vale_comments_do() -> TestResult {
    let suite = Suite::new("comment-controls-hakkiri");
    let root = project(&suite, "hakkiri", CommentSyntax::Hakkiri)?;
    let result = run(
        root.path(),
        &[
            "check",
            "--config",
            ".config/all.yaml",
            "--format",
            "json",
            "text",
        ],
        &[],
    )?;
    assert!(
        result.code == 0 || result.code == 1,
        "{}{}",
        result.out,
        result.err
    );
    let ours: BTreeSet<Row> = rows_of(&result.out)?;
    let vale: BTreeSet<Row> = vale_rows("text/")?
        .into_iter()
        .filter(|row| !row.0.ends_with("c6.md"))
        .collect();
    let (ours, vale) = (spots(&ours), spots(&vale));
    let only_vale: Vec<_> = vale.iter().filter(|spot| !ours.contains(spot)).collect();
    let only_ours: Vec<_> = ours.iter().filter(|spot| !vale.contains(spot)).collect();
    assert!(
        only_vale.is_empty() && only_ours.is_empty(),
        "only the Vale comments gave {only_vale:#?}, only the hakkiri comments gave {only_ours:#?}"
    );
    Ok(())
}

#[test]
fn vale_places_a_comment_wrongly_where_hakkiri_places_it_right() -> TestResult {
    let suite = Suite::new("comment-controls-differences");
    let root = project(&suite, "differences", CommentSyntax::Vale)?;
    let result = run(
        root.path(),
        &[
            "check",
            "--config",
            ".config/all.yaml",
            "--format",
            "json",
            "differences",
        ],
        &[],
    )?;
    assert!(
        result.code == 0 || result.code == 1,
        "{}{}",
        result.out,
        result.err
    );
    let ours = rows_of(&result.out)?;
    let vale = vale_rows("differences/")?;
    let only_vale: Vec<_> = vale.difference(&ours).cloned().collect();
    let only_ours: BTreeSet<Row> = ours.difference(&vale).cloned().collect();
    // Vale takes the place of a real `vale off` comment from the text of a
    // multi-line code span.
    // That span has the same words.
    // Vale hides the alerts between them: `D2 very` on line 2 of `d1.md`.
    let hidden = |rule: &str| row("differences/d1.md", 2, (9, 12), rule, "very");
    // Vale puts the alert of a strong element that contains a comment on the
    // comment.
    // That is columns 16 to 19 of `d2.md`, where `D6 very` stands at 46 to 49.
    assert_eq!(
        only_vale,
        [row("differences/d2.md", 1, (16, 19), "Team.Strong", "very")],
        "only Vale gave"
    );
    let expected: BTreeSet<Row> = [
        hidden("Team.Para"),
        hidden("Team.Raw"),
        hidden("Team.Sent"),
        hidden("Team.Words"),
        row("differences/d2.md", 1, (46, 49), "Team.Strong", "very"),
    ]
    .into_iter()
    .collect();
    assert_eq!(only_ours, expected, "only hakkiri gave");
    Ok(())
}

/// A rule that flags `very`, and one that flags `good`.
const FILLER: &str = indoc! {r#"
    extends: existence
    message: "Remove '%s'."
    level: warning
    scope: text
    ignorecase: true
    tokens:
      - very
"#};

/// A project with the style `Team` that has the rule `Filler`, and `a.md`.
fn small<'a>(suite: &'a Suite, name: &str, text: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Team/Filler.yml", FILLER);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md':
                styles: [Team]
              '*.rs':
                styles: [Team]
        "},
    );
    root.file("a.md", text);
    root
}

/// The alert lines of a run, without its summary line.
fn alerts(result: &Run) -> Vec<&str> {
    result
        .lines()
        .into_iter()
        .filter(|line| line.contains(" Team.Filler: "))
        .collect()
}

#[test]
fn a_level_comment_sets_the_level_from_there_until_the_rule_is_named_again() -> TestResult {
    let suite = Suite::new("comment-controls-level");
    let root = small(
        &suite,
        "level",
        indoc! {"
            A very one.

            <!-- hakkiri Team.Filler: error -->

            A very two.

            <!-- hakkiri Team.Filler: suggestion -->

            A very three.

            <!-- hakkiri Team.Filler: on -->

            A very four.
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    assert_eq!(
        alerts(&result),
        [
            "a.md:1:3: warning Team.Filler: Remove 'very'.",
            "a.md:5:3: error Team.Filler: Remove 'very'.",
            "a.md:9:3: suggestion Team.Filler: Remove 'very'.",
            "a.md:13:3: warning Team.Filler: Remove 'very'.",
        ],
        "{}",
        result.out
    );
    Ok(())
}

#[test]
fn a_level_comment_wins_over_the_level_the_config_sets() -> TestResult {
    let suite = Suite::new("comment-controls-config-level");
    let root = small(
        &suite,
        "config-level",
        indoc! {"
            <!-- hakkiri Team.Filler: error -->

            A very one.
        "},
    );
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md':
                styles: [Team]
                Team.Filler: suggestion
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(
        alerts(&result),
        ["a.md:3:3: error Team.Filler: Remove 'very'."],
        "{}",
        result.out
    );
    Ok(())
}

/// A rule whose pattern gives up on a long run of `a`: a fault of the rule.
const SLOW: &str = indoc! {"
        extends: existence
        message: m
        level: warning
        nonword: true
        tokens: ['(a+)+(?=b)c']
    "};

#[test]
fn a_level_leaves_a_rule_failure_an_error() -> TestResult {
    let suite = Suite::new("comment-controls-fault");
    let text = formatdoc!(
        "
            <!-- hakkiri Team.Slow: suggestion -->

            {}
        ",
        "a".repeat(50_000)
    );
    let root = small(&suite, "fault", &text);
    root.file("styles/Team/Slow.yml", SLOW);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md':
                styles: [Team]
                Team.Slow: suggestion
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}{}", result.out, result.err);
    let failures: Vec<&str> = result
        .lines()
        .into_iter()
        .filter(|line| line.contains(" Team.Slow: "))
        .collect();
    assert!(
        matches!(failures.as_slice(), [line] if line.contains(": error Team.Slow: ")),
        "{failures:?}"
    );
    Ok(())
}

#[test]
fn a_comment_in_a_source_file_turns_nothing_off() -> TestResult {
    let suite = Suite::new("comment-controls-source");
    let root = small(&suite, "source", "Fine.\n");
    root.file(
        "a.rs",
        indoc! {"
            //! A very one.
            //!
            //! <!-- hakkiri off -->
            //!
            //! A very two.

            fn main() {}
        "},
    );
    let result = run(root.path(), &["check", "a.rs"], &[])?;
    let lines: Vec<&str> = alerts(&result);
    assert_eq!(lines.len(), 2, "{}", result.out);
    Ok(())
}
