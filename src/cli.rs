//! The command-line grammar: one struct of arguments per verb. A flag's doc
//! comment is its `--help` text.

mod skill;

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use ctl_core::prelude::App;
use ctl_core::{ColorLong, EnvPrefix, FormatLong};
use serde::Deserialize;

use crate::rule::Level;

/// Builds the configured [`App`] for `hakkiri`.
#[must_use]
pub fn app() -> App<Cli> {
    App::<Cli>::new("hakkiri")
        .command_metas(skill::command_meta())
        .skill(skill::doc())
        .view(|cli| cli.format.view(cli.color.color()))
}

/// The whole command line. Every long option also reads `HAKKIRI_<LONG>`, such
/// as `HAKKIRI_CONFIG` or `HAKKIRI_FORMAT`; the command line wins over the
/// variable.
#[derive(Debug, Parser)]
#[command(
    version,
    about = "A prose linter for Markdown, MDX and source comments",
    arg_required_else_help = true,
    env_prefix = "HAKKIRI"
)]
pub struct Cli {
    /// The verb to run.
    #[command(subcommand)]
    pub command: Command,

    /// `--format`, shared by every verb.
    #[command(flatten)]
    pub format: FormatLong,

    /// `--color` and `--no-color`, shared by every verb.
    #[command(flatten)]
    pub color: ColorLong,
}

/// The verbs.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Lint files and directories under the project config.
    Check(CheckArgs),
    /// Run the test cases of rule files and of `*.test.yml` files.
    Test(TestArgs),
}

/// Arguments of `hakkiri test`.
#[derive(Args, Debug)]
pub struct TestArgs {
    /// Rule files, test files and directories that contain them.
    /// Defaults to the current directory.
    #[arg(value_hint = clap::ValueHint::AnyPath)]
    pub paths: Vec<PathBuf>,

    /// The project config, read only by a case that runs through it. Searches
    /// upward for `.config/hakkiri.yaml` or `.config/hakkiri.yml` to the
    /// repository boundary.
    #[arg(long, value_hint = clap::ValueHint::FilePath)]
    pub config: Option<PathBuf>,

    /// The folder that keeps fetched packages, read only by a case that runs
    /// through a config that pins a package by `url`. Defaults to the per-user
    /// cache folder `hakkiri`.
    #[arg(long, value_hint = clap::ValueHint::DirPath)]
    pub cache_dir: Option<PathBuf>,

    /// Fail when a rule under the paths flags nothing in any case.
    #[arg(long)]
    pub coverage: bool,
}

/// Arguments of `hakkiri check`.
#[derive(Args, Debug)]
pub struct CheckArgs {
    /// Files and directories to lint. Defaults to the current directory.
    #[arg(value_hint = clap::ValueHint::AnyPath)]
    pub paths: Vec<PathBuf>,

    /// The project config. Searches upward for `.config/hakkiri.yaml` or
    /// `.config/hakkiri.yml` to the repository boundary.
    #[arg(long, value_hint = clap::ValueHint::FilePath)]
    pub config: Option<PathBuf>,

    /// The folder that keeps fetched packages. Defaults to the per-user cache
    /// folder `hakkiri`.
    #[arg(long, value_hint = clap::ValueHint::DirPath)]
    pub cache_dir: Option<PathBuf>,

    /// The lowest level of an alert that makes the run exit 1. Defaults to the
    /// config's `fail_level`, then to `error`.
    #[arg(long, value_enum)]
    pub fail_level: Option<FailLevel>,

    /// Whether a walk skips what git ignores: `--gitignore=false` reads it.
    /// Defaults to the config's `gitignore`, then to `true`.
    #[arg(
        long,
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        conflicts_with = "no_gitignore"
    )]
    pub gitignore: Option<bool>,

    /// Read the files git ignores: the same as `--gitignore=false`.
    #[arg(long)]
    pub no_gitignore: bool,

    /// Lint the files whose header comment has the marker `@generated`.
    /// Defaults to the config's `generated`, then to `false`.
    #[arg(
        long,
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub generated: Option<bool>,

    /// What to do with a file given on the command line that is not linted.
    /// No glob selects it, `ignore` matches it, or it is generated.
    /// Defaults to the config's `on_unmatched`, then to `warn`.
    #[arg(long, value_enum)]
    pub on_unmatched: Option<Reaction>,

    /// What to do with a pattern of `ignore` that decides no file, in a run
    /// that walks the whole project. Defaults to the config's
    /// `on_unused_ignore`, then to `warn`.
    #[arg(long, value_enum)]
    pub on_unused_ignore: Option<Reaction>,

    /// What to do with an entry of `ignore` that has no `reason`. Defaults to
    /// the config's `on_missing_reason`, then to `ignore`.
    #[arg(long, value_enum)]
    pub on_missing_reason: Option<Reaction>,

    /// What to do with a selected file that no reader reads: read it as plain
    /// text, or warn, fail or print nothing. Defaults to the config's
    /// `on_unknown`, then to `text`.
    #[arg(long, value_enum)]
    pub on_unknown: Option<OnUnknown>,

    /// How many words a code span counts as in a word count, and in the
    /// metrics built on words. 0 counts it as Vale does. Defaults to the
    /// `code_span_size` of the file's glob, then of the config, then to 1.
    #[arg(long, value_name = "WORDS")]
    pub code_span_size: Option<u8>,
}

impl CheckArgs {
    /// Whether a walk skips what git ignores: `--no-gitignore`, else
    /// `--gitignore`, which also reads its variable, else the config's value,
    /// else yes.
    #[must_use]
    pub fn gitignore(&self, config: Option<bool>) -> bool {
        if self.no_gitignore {
            false
        } else {
            self.gitignore.or(config).unwrap_or(true)
        }
    }
}

/// What a run does with a file that a glob selects and that no reader reads.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum OnUnknown {
    /// Read it as plain text.
    #[default]
    Text,
    /// Print a warning and skip it.
    Warn,
    /// Fail the run: exit 2.
    Error,
    /// Skip it and print nothing.
    Ignore,
}

/// What a run does about something it finds wrong with its files or its config.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Reaction {
    /// Print a warning and go on.
    Warn,
    /// Fail the run: exit 2.
    Error,
    /// Print nothing.
    Ignore,
}

/// The levels `--fail-level` takes, and the config's `fail_level`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum FailLevel {
    /// Any alert fails the run.
    Suggestion,
    /// A warning or an error fails the run.
    Warning,
    /// Only an error fails the run.
    #[default]
    Error,
}

impl From<FailLevel> for Level {
    fn from(level: FailLevel) -> Self {
        match level {
            FailLevel::Suggestion => Self::Suggestion,
            FailLevel::Warning => Self::Warning,
            FailLevel::Error => Self::Error,
        }
    }
}
