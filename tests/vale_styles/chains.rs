//! Split integration tests for `vale_styles`.

use super::*;

#[test]
fn a_parent_may_sit_in_another_package() -> TestResult {
    let suite = Suite::new("vale-package");
    let root = suite.scenario("package");
    root.file(
        "one/Kid/Child.yml",
        indoc! {"
        extends: Base.Parent
        level: error
    "},
    );
    root.file("two/Base/Parent.yml", PARENT);
    root.file(
        ".config/hakkiri.yaml",
        indoc! {"
            packages:
              - path: one
              - path: two
            files:
              '*.md': {styles: [Kid]}
        "},
    );
    root.file("a.md", TEXT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 1, "{}", all(&result));
    assert_eq!(result.lines().last(), Some(&"3 alerts in 1 file"));
    Ok(())
}

#[test]
fn a_child_keeps_its_own_cases_and_drops_those_of_its_parent() -> TestResult {
    let suite = Suite::new("vale-cases");
    let root = project(
        &suite,
        "cases",
        indoc! {"
            extends: Base.Parent
            tokens+:
              - delta
            tests:
              - name: child case
                input: delta
                contains: Kid.Child
        "},
        KID,
    );
    root.file("styles/Base/Sub.yml", SWAPS);
    let result = run(root.path(), &["test", "styles"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(result.lines(), ["2 files, 2 passed, 0 failed"]);
    Ok(())
}

#[test]
fn an_extends_that_names_a_file_outside_the_package_does_not_read_it() -> TestResult {
    let suite = Suite::new("vale-outside");
    let root = suite.scenario("outside");
    root.file("outside/Out/Rule.yml", PARENT);
    let outside = root.path().join("outside").join("Out");
    let child = format!("extends: '{}.Rule'\n", outside.display());
    root.file("styles/Kid/Child.yml", &child);
    root.file(".config/hakkiri.yaml", KID);
    root.file("a.md", TEXT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", all(&result));
    assert!(!all(&result).contains("Parent: found"), "{}", all(&result));
    Ok(())
}

#[test]
fn a_chain_over_ten_rules_is_refused() -> TestResult {
    let suite = Suite::new("vale-deep");
    let root = project(&suite, "deep", "extends: Chain.R0\n", KID);
    for step in 0..11 {
        root.file(
            format!("styles/Chain/R{step}.yml"),
            format!("extends: Chain.R{}\n", step + 1),
        );
    }
    root.file("styles/Chain/R11.yml", PARENT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", all(&result));
    assert!(
        all(&result).contains("the inheritance chain is over 10 rules deep"),
        "{}",
        all(&result)
    );
    Ok(())
}

#[test]
fn off_leaves_out_a_rule_hakkiri_cannot_run() -> TestResult {
    let suite = Suite::new("vale-script-off");
    let root = cannot(
        &suite,
        "off",
        SCRIPT,
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Kid], Kid.Cannot: off}
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(result.lines().last(), Some(&"3 alerts in 1 file"));
    assert!(!all(&result).contains("failed"), "{}", all(&result));
    Ok(())
}

#[test]
fn a_rule_hakkiri_cannot_run_is_ignored_in_a_style_no_glob_lists() -> TestResult {
    let suite = Suite::new("vale-script-unlisted");
    let root = cannot(
        &suite,
        "unlisted",
        SCRIPT,
        indoc! {"
            packages:
              - path: styles
            files:
              '*.md': {styles: [Other]}
        "},
    );
    root.file(
        "styles/Other/Plain.yml",
        indoc! {"
            extends: existence
            message: Plain
            tokens: [swapme]
        "},
    );
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(
        result.lines(),
        ["a.md:1:24: warning Other.Plain: Plain", "1 alert in 1 file"]
    );
    Ok(())
}

#[test]
fn a_level_or_on_does_not_make_a_rule_hakkiri_cannot_run_run() -> TestResult {
    let suite = Suite::new("vale-script-level");
    for (name, setting) in [("level", "warning"), ("on", "on")] {
        let root = cannot(
            &suite,
            name,
            SCRIPT,
            &formatdoc!(
                "
                    packages:
                      - path: styles
                    files:
                      '*.md': {{styles: [Other], Kid.Cannot: {setting}}}
                "
            ),
        );
        root.file(
            "styles/Other/Plain.yml",
            indoc! {"
                extends: existence
                message: Plain
                tokens: [swapme]
            "},
        );
        let result = run(root.path(), &["check"], &[])?;
        assert_eq!(result.code, 2, "{name}: {}", all(&result));
        assert!(
            all(&result).contains("set `Kid.Cannot: off` under `files` to leave it out"),
            "{name}: {}",
            all(&result)
        );
    }
    Ok(())
}

#[test]
fn a_child_of_a_script_rule_is_a_rule_hakkiri_cannot_run() -> TestResult {
    let suite = Suite::new("vale-script-child");
    let root = cannot(
        &suite,
        "child",
        indoc! {"
        extends: Kid.Base
        message: Child
    "},
        KID,
    );
    root.file("styles/Kid/Base.yml", SCRIPT);
    let result = run(root.path(), &["check"], &[])?;
    assert_eq!(result.code, 2, "{}", all(&result));
    assert!(all(&result).contains("Kid.Cannot"), "{}", all(&result));
    Ok(())
}

#[test]
fn the_cases_of_a_rule_hakkiri_cannot_run_are_reported_as_not_run() -> TestResult {
    let suite = Suite::new("vale-script-cases");
    let root = cannot(
        &suite,
        "cases",
        &formatdoc!(
            "
            {SCRIPT}tests:
              - name: script case
                input: alpha
                contains: Script
        "
        ),
        KID,
    );
    let result = run(root.path(), &["test", "styles"], &[])?;
    assert_eq!(result.code, 2, "{}", all(&result));
    assert!(
        all(&result).contains("its cases did not run"),
        "{}",
        all(&result)
    );
    assert!(
        result
            .lines()
            .iter()
            .any(|line| line.ends_with("1 files, 1 passed, 0 failed")
                || line.ends_with("1 file, 1 passed, 0 failed")),
        "{}",
        all(&result)
    );
    Ok(())
}

#[test]
fn a_case_through_a_config_that_lists_a_rule_hakkiri_cannot_run_is_not_run() -> TestResult {
    let suite = Suite::new("vale-script-project-case");
    let root = cannot(&suite, "project-case", SCRIPT, KID);
    root.file(
        "through.test.yml",
        indoc! {"
            - name: through the config
              input: alpha
              contains: Kid.Parent
        "},
    );
    let result = run(root.path(), &["test"], &[])?;
    assert_eq!(result.code, 2, "{}", all(&result));
    assert!(
        all(&result).contains("did not run: Kid.Cannot"),
        "{}",
        all(&result)
    );
    Ok(())
}

#[test]
fn voices_and_std_pass_their_own_cases() -> TestResult {
    let suite = Suite::new("vale-upstream-cases");
    let root = upstream_project(&suite, "cases", "  '*.md': {styles: []}\n");
    let base = upstream();
    let voices = base.join("voices");
    let std = base.join("upstream/Std");
    let result = run(
        root.path(),
        &[
            "test",
            "--coverage",
            &voices.display().to_string(),
            &std.display().to_string(),
        ],
        &[],
    )?;
    assert_eq!(result.code, 0, "{}", all(&result));
    assert_eq!(
        result.lines(),
        ["48 files, 103 passed, 0 failed, 0 uncovered"]
    );
    Ok(())
}
