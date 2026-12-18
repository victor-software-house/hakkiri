//! A Vale style loads as it is: a rule may extend another rule.
//! hakkiri reports a rule it cannot run while the rest of its style runs.
//!
//! Each test writes a project in a temporary directory, runs the binary in it,
//! and reads the exit status and the streams. The last tests run the three
//! upstream styles committed under `tests/fixtures/vale-styles`.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

#[path = "vale_styles/chains.rs"]
mod chains;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use ctl_core::{formatdoc, indoc};

mod common;
#[path = "common/fixture.rs"]
mod fixture;

use common::{Run, run};
use ctl_core::fixture::{Root, Suite};
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

/// A parent that flags three words, as a warning.
const PARENT: &str = indoc! {"
    extends: existence
    message: \"Parent: found %s\"
    level: warning
    scope: text
    ignorecase: true
    tokens:
      - alpha
      - beta
      - gamma
    tests:
      - name: parent case
        input: alpha
        contains: Parent
"};

/// A parent that swaps two words, as a suggestion.
const SWAPS: &str = indoc! {"
    extends: substitution
    message: \"Sub: use %s instead of %s\"
    level: suggestion
    swap:
      swapme: swapped
      delta: delta2
"};

/// A text every rule here flags: the five words start at columns 1, 7, 12, 18
/// and 24.
const TEXT: &str = "alpha beta gamma delta swapme\n";

/// The config that runs the style `Kid`, from the package `styles`.
const KID: &str = indoc! {"
    packages:
      - path: styles
    files:
      '*.md': {styles: [Kid]}
"};

/// A project with `Base/Parent.yml`, `Base/Sub.yml` and the config `config`,
/// and `child` as `Kid/Child.yml`.
fn project<'a>(suite: &'a Suite, name: &str, child: &str, config: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Base/Parent.yml", PARENT);
    root.file("styles/Base/Sub.yml", SWAPS);
    root.file("styles/Kid/Child.yml", child);
    root.file(".config/hakkiri.yaml", config);
    root.file("a.md", TEXT);
    root
}

/// Everything a run printed.
fn all(result: &Run) -> String {
    format!("{}{}", result.out, result.err)
}

#[rstest]
#[case::both(
    "both",
    indoc! {"
        extends: Base.Parent
        tokens:
          - gamma
        tokens+:
          - delta
    "}
)]
#[case::missing_entry(
    "missing-entry",
    indoc! {"
        extends: Base.Parent
        tokens-:
          - missing
    "}
)]
#[case::cycle(
    "cycle",
    indoc! {"
        extends: Kid.Child
        level: error
    "}
)]
#[case::built_in("built-in", "extends: Vale.Terms\n")]
#[case::absent("absent", "extends: Base.Absent\n")]
#[case::no_parent(
    "no-parent",
    indoc! {"
        extends: existence
        message: x
        tokens: [a]
        tokens+:
          - b
    "}
)]
fn a_chain_vale_refuses_is_refused(#[case] name: &str, #[case] child: &str) -> TestResult {
    let suite = Suite::new(&format!("vale-faults-{name}"));
    let root = project(&suite, name, child, KID);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{name}: {}", all(&result));
    let root_pattern = regex::escape(&root.path().to_string_lossy());
    insta::with_settings!({
        filters => vec![(root_pattern.as_str(), "<ROOT>")],
        snapshot_suffix => name,
        omit_expression => true,
    }, {
        insta::assert_snapshot!(all(&result).trim());
    });
    Ok(())
}

#[rstest]
#[case::slash("slash", "/etc/x.y")]
#[case::dots("dots", "Std..Rule")]
#[case::empty_style("empty-style", ".Rule")]
#[case::parent("parent", "Base..Parent")]
#[case::backslash("backslash", "Std\\Rule.Sub")]
fn an_extends_that_is_no_rule_name_is_refused_and_reads_nothing_outside(
    #[case] name: &str,
    #[case] extends: &str,
) -> TestResult {
    let suite = Suite::new(&format!("vale-escape-{name}"));
    let root = project(&suite, name, &format!("extends: '{extends}'\n"), KID);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{name}: {}", all(&result));
    let root_pattern = regex::escape(&root.path().to_string_lossy());
    insta::with_settings!({
        filters => vec![(root_pattern.as_str(), "<ROOT>")],
        snapshot_suffix => name,
        omit_expression => true,
    }, {
        insta::assert_snapshot!(all(&result).trim());
    });
    Ok(())
}

/// A rule hakkiri cannot run: a script.
const SCRIPT: &str = indoc! {"
        extends: script
        message: Script
        script: |
          text := import(\"text\")
          matches := []
    "};

/// A rule hakkiri cannot run: a selector over rendered HTML.
const DOC: &str = indoc! {"
    extends: existence
    message: Doc
    scope: doc(h1)
    tokens: [alpha]
"};

/// A project whose style `Kid` has the rule `Parent`, as a warning, and the
/// rule `Cannot` from `cannot`, with `config`.
fn cannot<'a>(suite: &'a Suite, name: &str, cannot: &str, config: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Kid/Parent.yml", PARENT);
    root.file("styles/Kid/Cannot.yml", cannot);
    root.file(".config/hakkiri.yaml", config);
    root.file("a.md", TEXT);
    root
}

#[rstest]
#[case::script("script", SCRIPT)]
#[case::doc("doc", DOC)]
fn a_rule_hakkiri_cannot_run_fails_the_run_while_the_rest_of_its_style_runs(
    #[case] name: &str,
    #[case] rule: &str,
) -> TestResult {
    let suite = Suite::new(&format!("vale-script-{name}"));
    let root = cannot(&suite, name, rule, KID);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{name}: {}", all(&result));
    let root_pattern = regex::escape(&root.path().to_string_lossy());
    insta::with_settings!({
        filters => vec![(root_pattern.as_str(), "<ROOT>")],
        snapshot_suffix => name,
        omit_expression => true,
    }, {
        insta::assert_snapshot!(all(&result).trim());
    });
    Ok(())
}

/// The config that lists one style and turns on a rule of another.
const CLASH: &str = indoc! {"
        packages:
          - path: styles
        files:
          '*.md': {styles: [Other], Kid.Cannot: warning}
    "};

/// A runnable rule that flags a word of [`TEXT`].
const RUNNABLE: &str = indoc! {"
    extends: existence
    message: Runnable
    level: warning
    tokens: [alpha]
"};

/// A project whose rule `Kid.Cannot` has two files, `Cannot.custom.yml` first
/// and `Cannot.yml` after it.
fn clash<'a>(suite: &'a Suite, name: &str, custom: &str, later: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("styles/Kid/Cannot.custom.yml", custom);
    root.file("styles/Kid/Cannot.yml", later);
    root.file(
        "styles/Other/Plain.yml",
        indoc! {"
            extends: existence
            message: Plain
            tokens: [swapme]
        "},
    );
    root.file(".config/hakkiri.yaml", CLASH);
    root.file("a.md", TEXT);
    root
}

#[test]
fn a_later_file_that_hakkiri_cannot_run_replaces_an_earlier_runnable_rule() -> TestResult {
    let suite = Suite::new("vale-clash-script-last");
    let root = clash(&suite, "last", RUNNABLE, SCRIPT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", all(&result));
    let root_str = root.path().to_string_lossy();
    insta::assert_snapshot!(all(&result).replace(root_str.as_ref(), "<ROOT>").trim(), @"
    a.md:1:24: warning Other.Plain: Plain
    failed <ROOT>/styles/Kid/Cannot.yml: Kid.Cannot: extends: `script` rules run a Tengo program, and hakkiri runs none: set `Kid.Cannot: off` under `files` to leave it out
    1 alert in 1 file
    ");
    Ok(())
}

#[test]
fn a_later_runnable_file_replaces_an_earlier_rule_hakkiri_cannot_run() -> TestResult {
    let suite = Suite::new("vale-clash-runnable-last");
    let root = clash(&suite, "last", SCRIPT, RUNNABLE);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    insta::assert_snapshot!(all(&result).trim(), @"
    a.md:1:1: warning Kid.Cannot: Runnable
    a.md:1:24: warning Other.Plain: Plain
    2 alerts in 1 file
    ");
    Ok(())
}

/// The committed upstream styles.
fn upstream() -> PathBuf {
    fixture::path("tests/fixtures/vale-styles")
}

/// Copies `from` into `root` at `to`.
fn copy_into(root: &Root<'_>, from: &Path, to: &Path) -> TestResult {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_into(root, &entry.path(), &target)?;
        } else {
            root.file(target, fs::read(entry.path())?);
        }
    }
    Ok(())
}

/// A project whose config loads the packages of the committed styles.
fn upstream_project<'a>(
    suite: &'a Suite,
    name: &str,
    files: &str,
) -> Result<Root<'a>, Box<dyn Error>> {
    let root = suite.scenario(name);
    let base = upstream();
    copy_into(&root, &base.join("voices"), Path::new("voices"))?;
    root.file(
        "voices/config/vocabularies/Voices/accept.txt",
        indoc! {"
            useMemo
            React
            rerender
        "},
    );
    root.file(
        ".config/hakkiri.yaml",
        formatdoc!(
            "
                packages:
                  - path: 'voices'
                  - path: '{}'
                files:
                {files}",
            base.join("upstream").display()
        ),
    );
    Ok(root)
}

/// A sentence far above grade 8.
const DENSE: &str = "The institutional reorganization necessitated comprehensive interdepartmental communication regarding organizational responsibilities.\n";

#[test]
fn readability_runs_with_its_script_rule_turned_off() -> TestResult {
    let suite = Suite::new("vale-upstream-readability");
    let root = upstream_project(
        &suite,
        "readability",
        "  '*.md': {styles: [Readability], Readability.Polysyllables: off}\n",
    )?;
    root.file("a.md", DENSE);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    insta::assert_snapshot!(all(&result).trim(), @"
    a.md:1:1: warning Readability.AutomatedReadability: Try to keep the Automated Readability Index (41.97) below 8.
    a.md:1:1: warning Readability.ColemanLiau: Try to keep the Coleman–Liau Index grade (54.15) below 9.
    a.md:1:1: warning Readability.FleschKincaid: Try to keep the Flesch–Kincaid grade level (43.77) below 8.
    a.md:1:1: warning Readability.FleschReadingEase: Try to keep the Flesch reading ease score (-200.94) above 70.
    a.md:1:1: warning Readability.GunningFog: Try to keep the Gunning-Fog index (36.00) below 10.
    a.md:1:1: warning Readability.LIX: Try to keep the LIX score (100.00) below 35.
    a.md:1:1: warning Readability.SMOG: Try to keep the SMOG grade (20.27) below 10.
    7 alerts in 1 file
    ");
    Ok(())
}

#[test]
fn readability_fails_for_its_script_rule_until_it_is_turned_off() -> TestResult {
    let suite = Suite::new("vale-upstream-script");
    let root = upstream_project(&suite, "script", "  '*.md': {styles: [Readability]}\n")?;
    root.file("a.md", DENSE);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", all(&result));
    let manifest = fixture::path("");
    let manifest_str = manifest.to_string_lossy();
    insta::assert_snapshot!(
        all(&result)
            .replace(manifest_str.as_ref(), "<MANIFEST>")
            .trim()
    );
    Ok(())
}
#[test]
fn a_child_takes_the_fields_of_its_parent() -> TestResult {
    let suite = Suite::new("vale-child");
    let root = project(
        &suite,
        "child",
        indoc! {"
            extends: Base.Parent
            message: \"Child: found %s\"
            level: error
        "},
        KID,
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}", all(&result));
    assert_eq!(
        result.lines(),
        [
            "a.md:1:1: error Kid.Child: Child: found alpha",
            "a.md:1:7: error Kid.Child: Child: found beta",
            "a.md:1:12: error Kid.Child: Child: found gamma",
            "3 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_plus_key_adds_to_a_list_of_the_parent() -> TestResult {
    let suite = Suite::new("vale-plus");
    let root = project(
        &suite,
        "plus",
        indoc! {"
            extends: Base.Parent
            tokens+:
              - delta
        "},
        KID,
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(
        result.lines(),
        [
            "a.md:1:1: warning Kid.Child: Parent: found alpha",
            "a.md:1:7: warning Kid.Child: Parent: found beta",
            "a.md:1:12: warning Kid.Child: Parent: found gamma",
            "a.md:1:18: warning Kid.Child: Parent: found delta",
            "4 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_minus_key_removes_an_entry_of_a_list_of_the_parent() -> TestResult {
    let suite = Suite::new("vale-minus");
    let root = project(
        &suite,
        "minus",
        indoc! {"
            extends: Base.Parent
            tokens-:
              - beta
        "},
        KID,
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(
        result.lines(),
        [
            "a.md:1:1: warning Kid.Child: Parent: found alpha",
            "a.md:1:12: warning Kid.Child: Parent: found gamma",
            "2 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn plus_and_minus_edit_a_mapping_of_the_parent() -> TestResult {
    let suite = Suite::new("vale-mapping");
    let root = project(
        &suite,
        "mapping",
        indoc! {"
            extends: Base.Sub
            swap+:
              alpha: omega
            swap-:
              - delta
        "},
        KID,
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(
        result.lines(),
        [
            "a.md:1:1: suggestion Kid.Child: Sub: use omega instead of alpha",
            "a.md:1:24: suggestion Kid.Child: Sub: use swapped instead of swapme",
            "2 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_chain_of_three_rules_is_resolved() -> TestResult {
    let suite = Suite::new("vale-chain");
    let root = project(
        &suite,
        "chain",
        indoc! {"
            extends: Base.Parent
            tokens+:
              - delta
        "},
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md':
                styles: [Kid]
                Kid.Child: off
        "},
    );
    root.file(
        "styles/Kid/Grand.yml",
        indoc! {"
            extends: Kid.Child
            tokens-:
              - alpha
            level: error
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}", all(&result));
    assert_eq!(
        result.lines(),
        [
            "a.md:1:7: error Kid.Grand: Parent: found beta",
            "a.md:1:12: error Kid.Grand: Parent: found gamma",
            "a.md:1:18: error Kid.Grand: Parent: found delta",
            "3 alerts in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_child_reads_the_scope_of_its_parent() -> TestResult {
    let suite = Suite::new("vale-scope");
    let root = project(
        &suite,
        "scope",
        indoc! {"
        extends: Base.Scoped
        level: error
    "},
        KID,
    );
    root.file(
        "styles/Base/Scoped.yml",
        indoc! {"
            extends: existence
            message: \"Heading: found %s\"
            scope: heading
            tokens: [alpha]
        "},
    );
    root.file(
        "a.md",
        indoc! {"
        # alpha

        alpha here.
    "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}", all(&result));
    assert_eq!(
        result.lines(),
        [
            "a.md:1:3: error Kid.Child: Heading: found alpha",
            "1 alert in 1 file"
        ]
    );
    Ok(())
}

#[test]
fn a_parent_may_sit_in_a_nested_folder() -> TestResult {
    let suite = Suite::new("vale-nested");
    let root = project(&suite, "nested", "extends: Base.Deep.Parent\n", KID);
    root.file("styles/Base/Deep/Parent.yml", PARENT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(result.lines().last(), Some(&"3 alerts in 1 file"));
    Ok(())
}

#[test]
fn a_parent_may_sit_in_an_underscore_folder() -> TestResult {
    let suite = Suite::new("vale-inert");
    let root = project(&suite, "inert", "extends: Base._shared.Parent\n", KID);
    root.file("styles/Base/_shared/Parent.yml", PARENT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(
        result.lines(),
        [
            "a.md:1:1: warning Kid.Child: Parent: found alpha",
            "a.md:1:7: warning Kid.Child: Parent: found beta",
            "a.md:1:12: warning Kid.Child: Parent: found gamma",
            "3 alerts in 1 file"
        ]
    );
    Ok(())
}
