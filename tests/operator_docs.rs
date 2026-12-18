//! The operator contract: `hakkiri instructions` prints `src/instructions.md`,
//! and the instructions and the usage skill name every flag, variable and exit
//! code of `check`.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

#[path = "common/fixture.rs"]
mod fixture;

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::process::Command;

use regex::Regex;
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

/// The text of `relative`, a file of the crate.
fn crate_file(relative: &str) -> Result<String, Box<dyn Error>> {
    Ok(fs::read_to_string(fixture::path(relative))?)
}

/// The standard output of `hakkiri` with `args`, with colour variables removed.
fn output(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hakkiri"));
    for name in [
        "CLICOLOR",
        "CLICOLOR_FORCE",
        "FORCE_COLOR",
        "NO_COLOR",
        "COLORTERM",
    ] {
        command.env_remove(name);
    }
    let output = command.args(args).env("COLUMNS", "1000").output()?;
    Ok(String::from_utf8(output.stdout)?)
}

#[test]
fn the_command_prints_the_instructions_file() -> TestResult {
    let printed = output(&["instructions"])?;
    assert_eq!(
        printed.trim_end(),
        crate_file("src/instructions.md")?.trim_end()
    );
    Ok(())
}

#[rstest]
#[case::instructions("src/instructions.md")]
#[case::skill("skills/hakkiri/SKILL.md")]
fn both_documents_name_every_flag_variable_and_exit_code(#[case] file: &str) -> TestResult {
    let help = [output(&["check", "--help"])?, output(&["test", "--help"])?].join("\n");
    let names = Regex::new(r"--[a-z][a-z-]*|HAKKIRI_[A-Z_]+")?;
    let wanted: BTreeSet<&str> = names
        .find_iter(&help)
        .map(|found| found.as_str())
        .filter(|name| !matches!(*name, "--help" | "--version"))
        .collect();
    let required = BTreeSet::from(["--fail-level", "HAKKIRI_CONFIG"]);
    assert!(required.is_subset(&wanted), "{help}");
    let text = crate_file(file)?;
    let missing_names: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|name| !text.contains(name))
        .collect();
    assert_eq!(missing_names, Vec::<&str>::new(), "{file}");
    let missing_codes: Vec<&str> = ["| 0 |", "| 1 |", "| 2 |"]
        .into_iter()
        .filter(|code| !text.contains(code))
        .collect();
    assert_eq!(missing_codes, Vec::<&str>::new(), "{file}");
    Ok(())
}

#[test]
fn the_skill_names_the_crate_version() -> TestResult {
    let skill = crate_file("skills/hakkiri/SKILL.md")?;
    let line = format!("version: {}\n", env!("CARGO_PKG_VERSION"));
    assert!(skill.contains(&line), "the skill's version is not {line}");
    Ok(())
}
