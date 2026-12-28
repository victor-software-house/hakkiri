//! The engine: one file's rules run over its tree, and the alerts they give.

use std::borrow::Borrow;

use crate::{
    alert::{Alert, Locator, settle},
    check::{Memory, run, run_summary},
    control::{Controls, styles_of},
    metric::{Variables, variables},
    rule::{Check, Exceptions, Rule},
    scope::Selector,
    select::{Block, SelectError, select},
    summary::{Summary, summarize},
    tree::{Scope, Tree},
};

/// How many words a code span counts as when nothing sets it.
pub const DEFAULT_CODE_SPAN_SIZE: u8 = 1;

/// The alerts of `rules` in one file, sorted by line and then by column.
///
/// `rules` is a slice of rules or of references to them.
/// So a caller can pick a few of many rules for a file and lend them without a
/// copy.
/// `tree` is the file's tree, `source` is its text, and `languages` are its
/// languages: its own, and its reader's when a mapping chose the reader.
///
/// A scope with a language reads the nodes in that language.
/// The nodes of a fenced code block are in the language of the fence.
/// Alerts at one place keep the order of their rules.
///
/// A rule whose pattern gives up on a block reports one `error` alert at the
/// block, and the other rules still run.
///
/// A Markdown file can turn rules off and on with comments: see
/// [`crate::control`].
/// When a comment turns a rule off for the element of a block, the rule reads
/// no text in it.
/// Alerts between the comment that turned the rule off and the one that turned
/// it on are left out.
///
/// Only `off` gates a `raw` rule, which reads the whole file.
/// Without a `scope`, or with `scope: text`, a `metric` or `readability` rule
/// measures the prose of the whole file.
/// That prose includes the comments of a code file, and the rule reports at the
/// start of the file.
/// With any other scope, it measures each block it selects.
///
/// A `readability` rule reports at column 1 of the first line of each block.
/// The counts and scores of that prose are worked out once, and each rule adds
/// only its `occurrences`.
/// The blocks of a scope are selected once, and every rule that reads the scope
/// shares them.
///
/// # Errors
///
/// Returns a [`SelectError`] when `tree` is not the tree of `source`.
pub fn lint<R: Borrow<Rule>>(
    rules: &[R],
    tree: &Tree,
    source: &str,
    languages: &[&'static langdex::Language],
) -> Result<Vec<Alert>, SelectError> {
    lint_accepting(rules, tree, source, languages, &[], DEFAULT_CODE_SPAN_SIZE)
}

/// The alerts of `rules` in one file, as [`lint`] gives them, with the
/// vocabularies of the file's globs held back too.
///
/// `accepted` contains the [`Exceptions`] of each vocabulary that a glob
/// matching the file lists.
/// A `metric` or `readability` rule counts each code span as `code_span_size`
/// words: [`DEFAULT_CODE_SPAN_SIZE`] by default, and 0 as Vale does.
///
/// An `existence`, `repetition`, `spelling` or `substitution` rule skips each
/// match that those vocabularies skip, besides its own exceptions, whatever it
/// sets for `vocab` and `nonword`.
/// A `capitalization` or `conditional` rule reads none of them.
///
/// # Errors
///
/// Returns a [`SelectError`] when `tree` is not the tree of `source`.
pub fn lint_accepting<R: Borrow<Rule>>(
    rules: &[R],
    tree: &Tree,
    source: &str,
    languages: &[&'static langdex::Language],
    accepted: &[&Exceptions],
    code_span_size: u8,
) -> Result<Vec<Alert>, SelectError> {
    let mut locator = Locator::new(source);
    let extension = tree.language.extension();
    let controls = Controls::new(
        &tree.comments,
        source,
        &styles_of(rules.iter().map(|rule| {
            let rule: &Rule = rule.borrow();
            rule.header.name.as_str()
        })),
    );
    let mut alerts = Vec::new();
    let mut measured: Option<(Summary, Option<Variables>)> = None;
    // The blocks of each scope, selected once for every rule that reads it:
    // selecting splits the sentences and builds the text of each block.
    let mut selected: Vec<(&Selector, Vec<Block<'_>>)> = Vec::new();
    for rule in rules {
        let rule: &Rule = rule.borrow();
        if matches!(rule.check, Check::Metric(_) | Check::Readability(_))
            && rule.scope.measures_file()
        {
            if measured.is_none() {
                // Vale takes the whole file as the summary of a plain-text file
                // (`lint.go` lines 539 to 544 at 66bbb85). That applies once
                // hakkiri reads a plain-text language, which it does not yet.
                let summary = summarize(tree, source, code_span_size)?;
                let base = variables(&summary.content, &summary.code, summary.elements);
                measured = Some((summary, base));
            }
            let hit = measured.as_ref().map_or(Ok(None), |(summary, base)| {
                base.as_ref()
                    .map_or(Ok(None), |base| run_summary(&rule.check, summary, base))
            });
            match hit {
                Ok(hit) => {
                    alerts.extend(hit.map(|hit| locator.alert_at(rule, 0, hit.messages(rule))));
                }
                Err(error) => alerts.push(locator.failure_at(rule, 0, error.to_string())),
            }
            continue;
        }
        let mut found = Vec::new();
        let mut failure = None;
        let mut memory = Memory::default();
        let at = if let Some(at) = selected.iter().position(|(scope, _)| *scope == &rule.scope) {
            at
        } else {
            selected.push((&rule.scope, select(&rule.scope, tree, source, languages)?));
            selected.len() - 1
        };
        let blocks: &[Block<'_>] = selected.get(at).map_or(&[], |(_, blocks)| blocks);
        'blocks: for block in blocks {
            // Vale reads the whole file at the end, after it has forgotten
            // every comment but `off`.
            let gated = |closes: usize| {
                if block.node.scope == Scope::Raw {
                    controls.off_at(closes)
                } else {
                    controls.gated(&rule.header.name, closes)
                }
            };
            // Each text that a tag inside the element flushes is gated at its
            // own byte.
            if block.node.flushes.iter().all(|at| gated(*at)) && gated(block.node.closes) {
                continue;
            }
            match run(
                &rule.check,
                &block.text,
                &mut memory,
                extension,
                accepted,
                code_span_size,
            ) {
                Ok(hits) => {
                    for hit in hits {
                        let place = block.text.file_range(hit.range.clone());
                        let closes = place
                            .clone()
                            .map_or(block.node.closes, |range| block.closes_for(range.start));
                        if gated(closes) || place.is_some_and(|range| tree.is_masked(&range)) {
                            continue;
                        }
                        let messages = hit.messages(rule);
                        let alert = if matches!(rule.check, Check::Readability(_)) {
                            Some(locator.alert_on_line(rule, &block.text, messages))
                        } else {
                            locator.alert(rule, &block.text, hit.range, messages)
                        };
                        found.extend(alert.filter(|alert| {
                            !controls.hides(
                                &alert.header.name,
                                &alert.matched,
                                (alert.line, alert.first_column),
                                closes,
                            )
                        }));
                    }
                }
                Err(error) => {
                    failure = Some(locator.failure(rule, &block.text, error.to_string()));
                    break 'blocks;
                }
            }
        }
        alerts.extend(settle(found, rule.limit));
        alerts.extend(failure);
    }
    alerts.sort_by_key(|alert| (alert.line, alert.first_column));
    Ok(alerts)
}

#[cfg(test)]
mod tests;
