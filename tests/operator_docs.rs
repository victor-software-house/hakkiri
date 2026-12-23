//! Tests for `hakkiri skill` and `hakkiri describe`.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

use std::collections::BTreeSet;
use std::error::Error;
use std::process::Command;

use regex::Regex;
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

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
    assert!(
        output.status.success(),
        "hakkiri {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}

#[test]
fn skill_stub_omits_binary_version_and_stub_version() -> TestResult {
    let stub = output(&["skill", "--stub"])?;
    let frontmatter: Vec<&str> = stub
        .lines()
        .skip(1)
        .take_while(|line| *line != "---")
        .collect();
    assert_eq!(stub.lines().next(), Some("---"), "{stub}");
    assert_eq!(
        frontmatter.first().copied(),
        Some("name: hakkiri"),
        "{stub}"
    );
    assert!(
        frontmatter
            .iter()
            .all(|line| !line.starts_with("version:") && !line.starts_with("stub-version:")),
        "stub frontmatter must omit version keys: {stub}"
    );
    Ok(())
}

#[rstest]
#[case::check("check")]
#[case::testing("testing")]
#[case::config("config")]
#[case::vocab("vocab")]
#[case::scopes("scopes")]
#[case::vale("vale")]
#[case::troubleshooting("troubleshooting")]
fn skill_topics_render_cleanly(#[case] slug: &str) -> TestResult {
    let rendered = output(&["skill", slug])?;
    assert_eq!(
        rendered.lines().next(),
        Some(format!("# hakkiri skill: {slug}").as_str())
    );
    Ok(())
}

#[test]
fn describe_and_live_guide_cover_flags_variables_and_exit_codes() -> TestResult {
    let help = [output(&["check", "--help"])?, output(&["test", "--help"])?].join("\n");
    let names = Regex::new(r"--[a-z][a-z-]*|HAKKIRI_[A-Z_]+")?;
    let wanted: BTreeSet<&str> = names
        .find_iter(&help)
        .map(|found| found.as_str())
        .filter(|name| !matches!(*name, "--help" | "--version"))
        .collect();
    let required = BTreeSet::from(["--fail-level", "HAKKIRI_CONFIG"]);
    assert!(required.is_subset(&wanted), "{help}");

    let describe = output(&["describe", "--json"])?;
    let missing_in_describe: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|name| {
            let clean = name.trim_start_matches("--");
            !describe.contains(clean) && !describe.contains(name)
        })
        .collect();
    assert_eq!(
        missing_in_describe,
        Vec::<&str>::new(),
        "describe --json missing flags/env vars"
    );

    let guide = output(&["skill"])?;
    let missing_codes: Vec<&str> = ["| 0 |", "| 1 |", "| 2 |"]
        .into_iter()
        .filter(|code| !guide.contains(code))
        .collect();
    assert_eq!(missing_codes, Vec::<&str>::new(), "hakkiri skill guide");
    Ok(())
}
