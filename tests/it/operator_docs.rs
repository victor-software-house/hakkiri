//! Tests for `hakkiri skill` and `hakkiri describe`.

use std::collections::BTreeSet;
use std::error::Error;
use std::process::Command;

use regex::Regex;
use rstest::rstest;
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

/// Collects every `--<long>` flag, `--<alias>`, and `env` binding from a
/// `CommandArgument` JSON array.
fn collect_argument_tokens(args: Option<&Value>, out: &mut BTreeSet<String>) {
    let Some(items) = args.and_then(Value::as_array) else {
        return;
    };
    for arg in items {
        if let Some(long) = arg.get("long").and_then(Value::as_str) {
            out.insert(format!("--{long}"));
        }
        if let Some(aliases) = arg.get("aliases").and_then(Value::as_array) {
            for alias in aliases.iter().filter_map(Value::as_str) {
                out.insert(format!("--{alias}"));
            }
        }
        if let Some(env) = arg.get("env").and_then(Value::as_str) {
            out.insert(env.to_owned());
        }
    }
}

/// Collects every documented flag and environment binding from `describe
/// --json`.
fn describe_tokens(json: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    collect_argument_tokens(json.get("arguments"), &mut found);
    if let Some(commands) = json.get("commands").and_then(Value::as_array) {
        for command in commands {
            collect_argument_tokens(command.get("arguments"), &mut found);
            collect_argument_tokens(command.get("inherited_arguments"), &mut found);
        }
    }
    found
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

    let describe: Value = serde_json::from_str(&output(&["describe", "--json"])?)?;
    let described = describe_tokens(&describe);
    let missing_in_describe: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|name| !described.contains(*name))
        .collect();
    assert_eq!(
        missing_in_describe,
        Vec::<&str>::new(),
        "describe --json missing flags/env vars"
    );

    let guide = output(&["skill"])?;
    let codes_present: BTreeSet<&str> = guide
        .lines()
        .filter(|line| line.starts_with('|'))
        .filter_map(|line| line.split('|').nth(1).map(str::trim))
        .collect();
    let missing_codes: Vec<&str> = ["0", "1", "2"]
        .into_iter()
        .filter(|code| !codes_present.contains(code))
        .collect();
    assert_eq!(missing_codes, Vec::<&str>::new(), "hakkiri skill guide");
    Ok(())
}
