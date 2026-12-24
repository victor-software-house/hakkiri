//! The engine's unit tests.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

use std::cell::Cell;
use std::error::Error;

use ctl_core::{formatdoc, indoc};

use super::lint;
use crate::rule::Rule;
use crate::select::SELECTIONS;
use crate::{Language, parse};

/// A rule that flags the word `needle`, in `scope`.
fn rule(name: &str, scope: &str) -> Result<Rule, Box<dyn Error>> {
    Ok(Rule::from_text(
        &format!("Team.{name}"),
        &format!("Team/{name}.yml"),
        &formatdoc!(
            r#"
            extends: existence
            message: "%s"
            scope: {scope}
            tokens: [{name}]
        "#
        ),
    )?)
}

#[test]
fn rules_that_read_one_scope_select_it_once() -> Result<(), Box<dyn Error>> {
    let source = indoc! {"
        One needle here. A second sentence.

        A paragraph.
    "};
    let tree = parse(Language::Markdown, source)?;
    let rules = [
        rule("one", "sentence")?,
        rule("two", "sentence")?,
        rule("three", "sentence")?,
        rule("four", "paragraph")?,
    ];
    let before = SELECTIONS.with(Cell::get);
    lint(&rules, &tree, source, tree.language.langdex().as_slice())?;
    let made = SELECTIONS.with(Cell::get) - before;
    assert_eq!(
        made, 2,
        "one selection for each scope, not one for each rule"
    );
    Ok(())
}
