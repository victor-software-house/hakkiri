//! The test cases of a rule file and of a `*.test.yml` file.
//!
//! A case contains a document and what linting it must give.
//! Both places read the same fields and reject a field a case does not define.
//! They also reject a case that asserts nothing, because that case passes
//! whatever the rule does.

use std::collections::HashSet;

use ctl_core::input::Input;
use garde::{Error, Validate};
use serde::Deserialize;

use super::{
    LoadError, at_tab,
    field::{Text, Texts, valid},
};
use crate::alert::Alert;

/// One case, as a file writes it.
#[derive(Debug, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[garde(allow_unvalidated)]
#[garde(custom(asserts))]
pub(super) struct CaseFields {
    #[garde(custom(named))]
    name: Text,
    #[serde(default)]
    #[garde(custom(valid))]
    about: Text,
    #[serde(default)]
    #[garde(custom(valid))]
    input: Text,
    #[serde(default)]
    #[garde(custom(valid))]
    format: Text,
    #[serde(default)]
    #[garde(custom(valid))]
    rule: Text,
    #[serde(default)]
    #[garde(custom(wanted))]
    want: Option<Text>,
    #[serde(default)]
    #[garde(custom(valid))]
    contains: Texts,
    #[serde(default)]
    #[garde(custom(valid))]
    absent: Texts,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "garde calls a custom rule with a reference to its context."
)]
fn named(value: &Text, ctx: &()) -> garde::Result {
    valid(value, ctx)?;
    if value.as_str().trim().is_empty() {
        Err(Error::new("every case needs a name"))
    } else {
        Ok(())
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    clippy::ref_option,
    reason = "garde calls a custom rule with a reference to the field and to its context."
)]
fn wanted(value: &Option<Text>, ctx: &()) -> garde::Result {
    value.as_ref().map_or(Ok(()), |text| valid(text, ctx))
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "garde calls a custom rule with a reference to its context."
)]
fn asserts(case: &CaseFields, _: &()) -> garde::Result {
    if case.want.is_some()
        || !case.contains.as_slice().is_empty()
        || !case.absent.as_slice().is_empty()
    {
        Ok(())
    } else {
        Err(Error::new(format!(
            "the case `{}` needs one of `want`, `contains` or `absent`, or it passes whatever the rule does",
            case.name.as_str()
        )))
    }
}

/// The names of a list of cases are each used once.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "garde calls a custom rule with a reference to its context."
)]
pub(super) fn unique(cases: &[CaseFields], _: &()) -> garde::Result {
    let mut seen = HashSet::new();
    cases
        .iter()
        .map(|case| case.name.as_str())
        .find(|name| !seen.insert(*name))
        .map_or(Ok(()), |name| {
            Err(Error::new(format!(
                "the name `{name}` is used by two cases: give each case its own name"
            )))
        })
}

/// The cases of a `*.test.yml` file: a list at the top.
#[derive(Debug, Deserialize, Validate)]
#[serde(transparent)]
struct CaseList(#[garde(dive, custom(unique))] Vec<CaseFields>);

/// One test case.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TestCase {
    /// What the report calls the case. It is unique in its file.
    pub name: String,
    /// A note for the reader, never asserted on.
    pub about: String,
    /// The document to lint.
    pub input: String,
    /// The extension `input` is read as, without the dot.
    pub format: String,
    /// The rule file this case isolates itself to, written relative to its
    /// test file, or `None` for a case that runs through the project config.
    pub rule: Option<String>,
    /// The exact output expected, where an empty text means no alerts.
    pub want: Option<String>,
    /// Text the output must contain.
    pub contains: Vec<String>,
    /// Text the output must not contain.
    pub absent: Vec<String>,
}

impl From<&CaseFields> for TestCase {
    fn from(fields: &CaseFields) -> Self {
        let format = fields.format.as_str().trim_start_matches('.');
        Self {
            name: fields.name.as_str().to_owned(),
            about: fields.about.as_str().to_owned(),
            input: fields.input.as_str().to_owned(),
            format: if format.is_empty() { "md" } else { format }.to_owned(),
            rule: Some(fields.rule.as_str())
                .filter(|rule| !rule.is_empty())
                .map(str::to_owned),
            want: fields.want.as_ref().map(|want| want.as_str().to_owned()),
            contains: fields.contains.as_slice().to_vec(),
            absent: fields.absent.as_slice().to_vec(),
        }
    }
}

impl TestCase {
    /// Why `output` fails this case, or `None` when it passes.
    ///
    /// `output` is one line per alert, as [`alert_lines`] writes it.
    /// `want` equals it once both are trimmed, each `contains` text appears
    /// in it, and no `absent` text does.
    #[must_use]
    pub fn verdict(&self, output: &str) -> Option<String> {
        self.want
            .as_deref()
            .filter(|want| output.trim() != want.trim())
            .map(|_| "output does not match".to_owned())
            .or_else(|| {
                self.contains
                    .iter()
                    .find(|text| !output.contains(*text))
                    .map(|missing| format!("output does not contain {missing:?}"))
            })
            .or_else(|| {
                self.absent
                    .iter()
                    .find(|text| output.contains(*text))
                    .map(|found| format!("output contains {found:?}"))
            })
    }
}

/// The alerts of a case as it sees them: one line each,
/// `line:column:Rule:message`, in order of line and column.
#[must_use]
pub fn alert_lines(alerts: &[Alert]) -> String {
    let mut rows: Vec<&Alert> = alerts.iter().collect();
    rows.sort_by_key(|alert| (alert.line, alert.first_column));
    let lines: Vec<String> = rows
        .iter()
        .map(|alert| {
            format!(
                "{}:{}:{}:{}",
                alert.line, alert.first_column, alert.header.name, alert.message
            )
        })
        .collect();
    if lines.is_empty() { String::new() } else { format!("{}\n", lines.join("\n")) }
}

/// Reads the cases of the `*.test.yml` file `file`, whose text is `text`.
///
/// # Errors
///
/// Returns a [`LoadError`] when the text is not a list of cases.
/// It also rejects:
///
/// - a case that has a field it does not define, or one of the wrong kind;
/// - a case with no name;
/// - a case that asserts nothing;
/// - two cases that share a name.
///
/// Each problem shows its line.
pub fn cases_from_text(file: &str, text: &str) -> Result<Vec<TestCase>, LoadError> {
    let input = Input::new(file, text);
    let list: CaseList = input.load().map_err(|error| at_tab(error, text))?;
    Ok(list.0.iter().map(TestCase::from).collect())
}
