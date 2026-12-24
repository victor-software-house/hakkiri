//! Split integration tests for `alerts`.

use rstest::rstest;

use super::*;

/// Eight whole-file metric rules cost about what one costs: the summary and
/// its scores are worked out once per file, not once per rule.
#[test]
fn eight_whole_file_metrics_over_sixty_thousand_lines() -> TestResult {
    let formulas = [
        "words",
        "sentences",
        "syllables",
        "flesch_kincaid",
        "gunning_fog",
        "smog",
        "lix",
        "coleman_liau",
    ];
    let rules = formulas
        .iter()
        .map(|formula| {
            Rule::from_text(
                &format!("Team.{formula}"),
                "Team/Rule.yml",
                &formatdoc!(
                    r#"
                        extends: metric
                        message: "%s"
                        formula: {formula}
                        condition: '> -1000000'
                    "#
                ),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let source = "A marker.\n".repeat(60_000);
    let tree = parse(Language::Markdown, &source)?;
    // The best of three runs of each, so a pause on a shared machine does not
    // fail correct code.
    let best = |rules: &[Rule]| -> Result<(usize, Duration), Box<dyn Error>> {
        let mut best = Duration::MAX;
        let mut count = 0;
        for _ in 0..3 {
            let start = Instant::now();
            count = lint(rules, &tree, &source, tree.language.langdex().as_slice())?.len();
            best = best.min(start.elapsed());
        }
        Ok((count, best))
    };
    let (one, one_time) = best(&rules[..1])?;
    let (eight, eight_time) = best(&rules)?;
    eprintln!("one rule: {one_time:?}, eight rules: {eight_time:?}");
    assert_eq!((one, eight), (1, 8));
    assert!(
        eight_time < one_time * 3,
        "eight rules took {eight_time:?}, one took {one_time:?}"
    );
    Ok(())
}

#[test]
fn an_alias_of_the_language() -> TestResult {
    let source = indoc! {"
        ```rs
        // A very good start.
        ```

        ```rust
        // A very good start.
        ```
    "};
    assert_eq!(very_in("a.md", source)?, [(2, 6), (6, 6)]);
    Ok(())
}

#[test]
fn a_rust_fence() -> TestResult {
    let source = indoc! {"
        Intro.

        ```rust
        // A very good start.
        let x = 1;
        ```
    "};
    assert_eq!(very_in("a.md", source)?, [(4, 6)]);
    Ok(())
}

#[test]
fn a_rustdoc_fence() -> TestResult {
    let source = indoc! {"
        ```rust,no_run
        // A very good start.
        ```
    "};
    assert_eq!(very_in("a.md", source)?, [(2, 6)]);
    Ok(())
}

#[test]
fn a_rust_fence_in_mdx() -> TestResult {
    let source = indoc! {"
        Intro.

        ```rust
        // A very good start.
        let x = 1;
        ```
    "};
    assert_eq!(very_in("a.mdx", source)?, [(4, 6)]);
    Ok(())
}

#[test]
fn a_fence_in_a_list_item() -> TestResult {
    let source = indoc! {"
        - Item.

           ```rust
           // A very good start.
           ```
    "};
    assert_eq!(very_in("a.md", source)?, [(4, 9)]);
    Ok(())
}

#[test]
fn a_scope_for_the_fences_language() -> TestResult {
    let rule = indoc! {r#"
            extends: existence
            message: "Found '%s'."
            scope: text.comment.rs
            tokens: [marker]
        "#};
    let source = indoc! {"
        ```rust
        // A marker.
        ```

        ```js
        // A marker.
        ```
    "};
    let found = alerts(&[("Team.Marker", rule)], "a.md", source)?;
    let lines: Vec<usize> = found.iter().map(|alert| alert.line).collect();
    assert_eq!(lines, [2], "one alert, in the Rust fence");
    Ok(())
}

#[rstest]
#[case::md("md")]
#[case::markdown("markdown")]
#[case::mdx("mdx")]
#[case::text("text")]
fn a_markdown_fence(#[case] info: &str) -> TestResult {
    let source = formatdoc!(
        "
        ```{info}
        A very good start.
        ```
    "
    );
    assert_eq!(very_in("a.md", &source)?, [], "{info}");
    Ok(())
}

#[test]
fn a_fence_of_a_language_with_no_comment_reader() -> TestResult {
    let source = indoc! {"
        ```python
        # A very good start.
        ```
    "};
    assert_eq!(very_in("a.md", source)?, []);
    Ok(())
}

#[test]
fn a_fence_with_no_info_string_or_an_indented_block() -> TestResult {
    let source = indoc! {"
        ```
        // A very good start.
        ```

            // A very good start.
    "};
    assert_eq!(very_in("a.md", source)?, []);
    Ok(())
}
