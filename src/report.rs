//! What a run gives back: one value that ctl-core prints as lines or as JSON.

use ctl_core::{Document, Present, view::Outcome};
use hakkiri::{
    alert::Alert,
    rule::{Level, LoadError, TestCase, Unrunnable},
};
use serde::{Serialize, Serializer, ser::SerializeStruct};

/// The result of a verb.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum Output {
    /// `hakkiri check`.
    Check(Check),
    /// `hakkiri test`.
    Test(Tests),
}

impl Present for Output {
    fn present(&self) -> Document {
        match self {
            Self::Check(check) => check.present(),
            Self::Test(tests) => tests.present(),
        }
    }

    fn outcome(&self) -> Outcome {
        match self {
            Self::Check(check) => check.outcome(),
            Self::Test(tests) => tests.outcome(),
        }
    }

    fn exit_code(&self) -> u8 {
        match self {
            Self::Check(check) => check.exit_code(),
            Self::Test(tests) => tests.exit_code(),
        }
    }
}

/// One alert, placed in a file.
#[derive(Debug)]
pub(crate) struct Row {
    path: String,
    alert: Alert,
}

impl Row {
    /// The row for `alert` in the file `path`.
    pub(crate) fn new(path: &str, alert: Alert) -> Self {
        Self {
            path: path.to_owned(),
            alert,
        }
    }

    /// The row's place, for sorting.
    pub(crate) fn place(&self) -> (&str, usize, usize) {
        (&self.path, self.alert.line, self.alert.first_column)
    }
}

impl Serialize for Row {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("Row", 11)?;
        state.serialize_field("path", &self.path)?;
        state.serialize_field("line", &self.alert.line)?;
        state.serialize_field("column", &self.alert.first_column)?;
        state.serialize_field("end_line", &self.alert.last_line)?;
        state.serialize_field("end_column", &self.alert.last_column)?;
        state.serialize_field("level", self.alert.header.level.name())?;
        state.serialize_field("rule", &self.alert.header.name)?;
        state.serialize_field("message", &self.alert.message)?;
        state.serialize_field("description", &self.alert.description)?;
        state.serialize_field("link", &self.alert.header.link)?;
        state.serialize_field("match", &self.alert.matched)?;
        state.end()
    }
}

/// Something that could not run: a file, or the config.
#[derive(Debug, Serialize)]
pub(crate) struct Failure {
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    config: Option<String>,
    message: String,
}

impl Failure {
    /// A file that could not be read, parsed or linted.
    pub(crate) fn file(path: &str, message: impl Into<String>) -> Self {
        Self {
            path: Some(path.to_owned()),
            config: None,
            message: message.into(),
        }
    }

    /// The faults of the config or of a rule file, each placed on its line.
    pub(crate) fn config(error: &LoadError) -> Vec<Self> {
        error
            .problems
            .iter()
            .map(|item| {
                let line = item
                    .problem
                    .line
                    .map_or_default(|line| format!("line {line}: "));
                let field = if item.problem.field.is_empty() {
                    String::new()
                } else {
                    format!("{}: ", item.problem.field)
                };
                Self {
                    path: None,
                    config: Some(item.file.clone()),
                    message: format!("{line}{field}{}", item.problem.message),
                }
            })
            .collect()
    }

    /// A rule hakkiri cannot run that the config lists: it has no rule to run
    /// and fails the run until the config turns it `off`.
    pub(crate) fn unrunnable(rule: &Unrunnable) -> Self {
        Self {
            path: None,
            config: Some(rule.problem.file.clone()),
            message: format!(
                "{}: {}: {}: set `{}: off` under `files` to leave it out",
                rule.name, rule.problem.problem.field, rule.problem.problem.message, rule.name
            ),
        }
    }

    /// Something the run finds about the config file `config`.
    pub(crate) fn in_config(config: &str, message: impl Into<String>) -> Self {
        Self {
            path: None,
            config: Some(config.to_owned()),
            message: message.into(),
        }
    }

    /// The path or config file the failure is about.
    pub(crate) fn subject(&self) -> &str {
        self.path
            .as_deref()
            .or(self.config.as_deref())
            .unwrap_or_default()
    }
}

/// The result of `hakkiri check`.
#[derive(Debug, Serialize)]
pub(crate) struct Check {
    alerts: Vec<Row>,
    failures: Vec<Failure>,
    files: usize,
    /// Whether the run stopped before it linted a file.
    #[serde(skip)]
    stopped: bool,
    /// The lowest level of an alert that fails the run.
    #[serde(skip)]
    fail_level: Level,
}

impl Check {
    /// A run that linted `files` files.
    pub(crate) fn new(
        mut alerts: Vec<Row>,
        mut failures: Vec<Failure>,
        files: usize,
        fail_level: Level,
    ) -> Self {
        alerts.sort_by(|a, b| a.place().cmp(&b.place()));
        failures.sort_by(|a, b| a.subject().cmp(b.subject()));
        Self {
            alerts,
            failures,
            files,
            stopped: false,
            fail_level,
        }
    }

    /// A run the config or a rule stopped before any file was linted.
    pub(crate) fn stopped(error: &LoadError, fail_level: Level) -> Self {
        Self {
            alerts: Vec::new(),
            failures: Failure::config(error),
            files: 0,
            stopped: true,
            fail_level,
        }
    }

    /// `1 alert in 3 files`.
    fn count(&self) -> String {
        let alerts = self.alerts.len();
        let files = self.files;
        format!(
            "{alerts} alert{} in {files} file{}",
            if alerts == 1 { "" } else { "s" },
            if files == 1 { "" } else { "s" },
        )
    }
}

impl Present for Check {
    /// A line per alert, then a line per failure, then the count.
    /// The output is plain text, because tools read these lines and a frame or
    /// a colour would break them.
    fn present(&self) -> Document {
        let mut lines: Vec<String> = self
            .alerts
            .iter()
            .map(|row| {
                format!(
                    "{}:{}:{}: {} {}: {}",
                    row.path,
                    row.alert.line,
                    row.alert.first_column,
                    row.alert.header.level.name(),
                    row.alert.header.name,
                    row.alert.message
                )
            })
            .collect();
        lines.extend(
            self.failures
                .iter()
                .map(|failure| format!("failed {}: {}", failure.subject(), failure.message)),
        );
        if !self.stopped {
            lines.push(self.count());
        }
        Document::new().verbatim(lines.join("\n"))
    }

    fn outcome(&self) -> Outcome {
        if self.stopped { Outcome::Error } else { Outcome::Success }
    }

    fn exit_code(&self) -> u8 {
        if self.stopped || !self.failures.is_empty() {
            2
        } else {
            u8::from(
                self.alerts
                    .iter()
                    .any(|row| row.alert.header.level >= self.fail_level),
            )
        }
    }
}

/// What running one case gave.
#[derive(Debug)]
pub(crate) struct CaseResult {
    pub(crate) file: String,
    pub(crate) case: TestCase,
    pub(crate) passed: bool,
    /// Why the case failed.
    pub(crate) reason: Option<String>,
    /// Why the case could not run.
    pub(crate) error: Option<String>,
    /// The alerts the case got, one per line, when it failed.
    pub(crate) got: Option<String>,
}

impl Serialize for CaseResult {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let want = self.failed_want();
        let fields = 3
            + usize::from(self.reason.is_some())
            + usize::from(self.error.is_some())
            + usize::from(self.got.is_some())
            + usize::from(want.is_some());
        let mut state = serializer.serialize_struct("CaseResult", fields)?;
        state.serialize_field("file", &self.file)?;
        state.serialize_field("name", &self.case.name)?;
        state.serialize_field("passed", &self.passed)?;
        if let Some(reason) = &self.reason {
            state.serialize_field("reason", reason)?;
        }
        if let Some(error) = &self.error {
            state.serialize_field("error", error)?;
        }
        if let Some(got) = &self.got {
            state.serialize_field("got", got)?;
        }
        if let Some(want) = want {
            state.serialize_field("want", want)?;
        }
        state.end()
    }
}

/// A rule no case makes flag anything.
#[derive(Debug, Serialize)]
pub(crate) struct Uncovered {
    /// The rule name.
    pub(crate) rule: String,
    /// The rule files that give the name, only when more than one does.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) files: Vec<String>,
}

/// Whether `hakkiri test` measured rule coverage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Coverage {
    Measured,
    Skipped,
}

/// The result of `hakkiri test`.
#[derive(Debug, Serialize)]
pub(crate) struct Tests {
    passed: usize,
    failed: usize,
    files: usize,
    results: Vec<CaseResult>,
    uncovered: Vec<Uncovered>,
    failures: Vec<Failure>,
    /// Whether the run checked coverage.
    #[serde(skip)]
    coverage: Coverage,
}

impl Tests {
    /// A run over `files` files with the `results` of its cases.
    pub(crate) fn new(
        files: usize,
        results: Vec<CaseResult>,
        uncovered: Vec<Uncovered>,
        mut failures: Vec<Failure>,
        coverage: Coverage,
    ) -> Self {
        failures.sort_by(|a, b| a.subject().cmp(b.subject()));
        let failed = results.iter().filter(|result| !result.passed).count();
        Self {
            passed: results.len() - failed,
            failed,
            files,
            results,
            uncovered,
            failures,
            coverage,
        }
    }

    /// `3 files, 41 passed, 1 failed`, and the uncovered rules when coverage
    /// ran.
    fn count(&self) -> String {
        let files = self.files;
        let uncovered = if self.coverage == Coverage::Measured {
            format!(", {} uncovered", self.uncovered.len())
        } else {
            String::new()
        };
        format!(
            "{files} file{}, {} passed, {} failed{uncovered}",
            if files == 1 { "" } else { "s" },
            self.passed,
            self.failed
        )
    }
}

impl CaseResult {
    fn failed_want(&self) -> Option<&str> {
        self.got.as_ref().and(self.case.want.as_deref())
    }

    /// The lines that say why the case failed or could not run.
    fn lines(&self) -> Vec<String> {
        match (&self.error, &self.reason) {
            (Some(error), _) => vec![format!(
                "could not run {}: {}: {error}",
                self.file, self.case.name
            )],
            (None, None) => Vec::new(),
            (None, Some(reason)) => {
                let mut lines = vec![
                    format!("failed {}: {}", self.file, self.case.name),
                    format!("  {reason}"),
                ];
                if !self.case.about.is_empty() {
                    lines.push(format!("  about: {}", self.case.about));
                }
                let got = self.got.as_deref().unwrap_or_default().trim();
                match self.failed_want() {
                    Some(want) => {
                        lines.extend(want.trim().lines().map(|line| format!("  - {line}")));
                        lines.extend(got.lines().map(|line| format!("  + {line}")));
                    }
                    None if got.is_empty() => lines.push("  got: no alerts".to_owned()),
                    None => {
                        lines.push("  got:".to_owned());
                        lines.extend(got.lines().map(|line| format!("    {line}")));
                    }
                }
                lines
            }
        }
    }
}

impl Present for Tests {
    /// A block per failed case, a line per rule no case fires, and the count:
    /// plain text, as the lines of `check` are.
    fn present(&self) -> Document {
        let mut lines: Vec<String> = self.results.iter().flat_map(CaseResult::lines).collect();
        lines.extend(
            self.failures
                .iter()
                .map(|failure| format!("failed {}: {}", failure.subject(), failure.message)),
        );
        lines.extend(self.uncovered.iter().map(|entry| {
            let rule = &entry.rule;
            if entry.files.is_empty() {
                format!("uncovered {rule}: no case makes it flag anything")
            } else {
                let files = entry.files.join(", ");
                format!("uncovered {rule} (named by {files}): no case makes it flag anything")
            }
        }));
        lines.push(self.count());
        Document::new().verbatim(lines.join("\n"))
    }

    fn exit_code(&self) -> u8 {
        if !self.failures.is_empty() || self.results.iter().any(|result| result.error.is_some()) {
            2
        } else {
            u8::from(self.failed > 0 || !self.uncovered.is_empty())
        }
    }
}
