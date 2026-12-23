//! Skill docs and command metadata for `hakkiri`.

mod config_topic;
mod topics;

use ctl_core::catalog::{CommandHints, CommandMeta, ErrorKindDoc};
use ctl_core::prelude::*;

use crate::cli::Cli;

/// Builds the skill document for `hakkiri skill`.
#[must_use]
pub(crate) fn doc() -> SkillDoc {
    SkillDoc::new()
        .description(const {
            SkillDescription::from_static(
                "Run the hakkiri prose linter on Markdown, MDX, and source comments: hakkiri check, hakkiri test, .config/hakkiri.yaml, rule packages, rule test cases, alert levels, and exit codes. Use when a repository has .config/hakkiri.yaml, a lint:prose task, or ProseStyle alerts.",
            )
        })
        .license("AGPL-3.0-or-later")
        .compatibility("Requires `hakkiri` on PATH.")
        .allowed_tool("Bash(hakkiri:*)")
        .section("Overview", overview())
        .commands_slot()
        .example("Lint the repository with project config", "hakkiri check")
        .example(
            "Emit machine-readable JSON alerts at warning level",
            "hakkiri check --fail-level warning --format json",
        )
        .example(
            "Run strict ignore and unmatched checks on specific paths",
            "hakkiri check --on-unmatched error --on-unused-ignore error docs README.md",
        )
        .example(
            "Run rule test cases with rule coverage enforcement",
            "hakkiri test --coverage",
        )
        .topic(topics::check())
        .topic(topics::testing())
        .topic(config_topic::config())
        .topic(topics::vocab())
        .topic(topics::scopes())
        .topic(topics::vale())
        .topic(topics::troubleshooting())
}

fn overview() -> Document {
    doc! {
        p {
            code { "hakkiri check" }
            " lints Markdown, MDX, and source comments (Rust, TypeScript, TSX, JavaScript, Go, Swift, YAML, TOML, Shell) under "
            code { ".config/hakkiri.yaml" } ". " code { "hakkiri test" }
            " runs rule test cases."
        }
        section("Output and exit status") {
            p {
                "Each alert prints as " code { "path:line:column: level Rule: message" }
                ", followed by the count line. Pass " code { "--format json" } " or "
                code { "--json" } " (" code { "HAKKIRI_JSON" } ") for one JSON object ("
                code { "alerts" } ", " code { "failures" } ", " code { "files" } "), or "
                code { "--stream" } " for NDJSON. JSON never contains ANSI escape bytes."
            }
            table {
                head { numeric("Exit"), "Meaning" }
                row { "0", { "No reported alert reaches " code { "--fail-level" } "." } }
                row {
                    "1",
                    {
                        "At least one reported alert reaches " code { "--fail-level" }
                        " (default " code { "error" }
                        "), or a test case failed or a rule is uncovered."
                    }
                }
                row {
                    "2",
                    "Config or rule fault, unreadable file, no path under project root, or invalid CLI arguments."
                }
            }
        }
        section("Precedence") {
            p {
                "CLI flags win over " code { "HAKKIRI_<LONG>" }
                " environment variables, which win over " code { ".config/hakkiri.yaml" }
                ", which wins over defaults. Empty environment variables count as unset."
            }
        }
    }
}

/// Adds read-only hints and exit codes for `hakkiri` verbs.
#[must_use]
pub(crate) fn configure_meta(app: App<Cli>) -> App<Cli> {
    let read_only = CommandHints::new().read_only().idempotent();
    let alerts_failed = ErrorKindDoc::new(
        "alerts",
        1,
        "Reported alert reached --fail-level, or a rule test failed / was uncovered",
    );
    let invalid_run = ErrorKindDoc::new(
        "config_or_usage",
        2,
        "Config or rule error, unreadable file, path outside project root, or invalid CLI arguments",
    );
    app.command_meta(
        CommandMeta::new(["check"])
            .hints(read_only)
            .error(alerts_failed.clone())
            .error(invalid_run.clone()),
    )
    .command_meta(
        CommandMeta::new(["test"])
            .hints(read_only)
            .error(alerts_failed)
            .error(invalid_run),
    )
}
