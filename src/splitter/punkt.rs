//! Punkt's decision: does the end mark of a token end a sentence?
//!
//! The decision follows Kiss and Strunk, "Unsupervised Multilingual Sentence
//! Boundary Detection" (Computational Linguistics 32(4), 2006).
//! It reads the four tables of the [`Model`]:
//!
//! 1. abbreviations, which a period does not end a sentence after;
//! 2. collocations, pairs a period between them does not split;
//! 3. sentence starters, words that often follow a sentence break;
//! 4. orthography, how a word was capitalized inside and between sentences.

use super::{
    model::Model,
    token::{Mark, NUMBER, Token},
};

/// Whether a bare number immediately precedes the current token.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Preceding {
    Number,
    Other,
}

/// Whether `current`, which is followed by `next`, ends a sentence.
pub(super) fn ends_sentence(
    model: &Model,
    current: &Token<'_>,
    next: &Token<'_>,
    preceding: Preceding,
) -> bool {
    if current.internal_after {
        return false;
    }
    match current.mark {
        Mark::None => false,
        Mark::Strong => true,
        Mark::Period | Mark::Ellipsis => after_period(model, current, next, preceding),
    }
}

/// The decision for a token that ends in a period or an ellipsis.
fn after_period(
    model: &Model,
    current: &Token<'_>,
    next: &Token<'_>,
    preceding: Preceding,
) -> bool {
    // `vs.` sets two things against each other.
    // A capital or a number after it stays in the same sentence.
    if current.is_versus() {
        return false;
    }
    let first = current.first_look(model.abbreviations());
    let next_first = next.first_look(model.abbreviations());
    let kind = current.kind_without_period();
    let next_kind = next.kind_without_sentence_period(next_first);
    // A collocation: the period belongs to an abbreviation here.
    if model.is_collocation(&kind, &next_kind) {
        false
    } else {
        let initial = current.is_initial();
        let starts = starts_sentence(model, next, &next_kind);
        // The abbreviation of a unit after a number, as in `5 ms.`, ends the
        // sentence before a capitalized word, which no name follows.
        let unit_break = first.abbreviation
            && preceding == Preceding::Number
            && current.is_unit()
            && next.first_upper();
        // An abbreviation or an ellipsis ends the sentence only when the next
        // word is known to start one.
        let abbrev_break = (first.abbreviation || first.ellipsis)
            && !initial
            && (starts == Some(true) || (next.first_upper() && model.is_starter(&next_kind)));
        // An initial or a number ends the sentence unless the next word is
        // known not to start one (or continues a chain such as `J. R. R.`).
        let continued_initial_or_number = (initial || kind == NUMBER)
            && ((initial && next.is_initial())
                || match starts {
                    Some(false) => true,
                    None => {
                        initial && next.first_upper() && !model.orthography(&next_kind).has_lower()
                    }
                    Some(true) => false,
                });
        match (unit_break || abbrev_break, continued_initial_or_number) {
            (true, _) => true,
            (false, true) => false,
            (false, false) => first.sentence_break,
        }
    }
}

/// Whether the capitalization of `next` shows that it starts a sentence, shows
/// that it does not, or shows nothing.
fn starts_sentence(model: &Model, next: &Token<'_>, next_kind: &str) -> Option<bool> {
    // Punctuation on its own never starts a sentence. Quotes and brackets on
    // their own are no evidence.
    let punctuation = next.word == "."
        || (next.word.is_empty() && (next.mark != Mark::None || next.internal_after));
    if punctuation {
        Some(false)
    } else {
        let seen = model.orthography(next_kind);
        match (
            next.first_upper() && seen.has_lower() && !seen.middle_upper(),
            next.first_lower() && (seen.has_upper() || !seen.begins_lower()),
        ) {
            (true, _) => Some(true),
            (false, true) => Some(false),
            (false, false) => None,
        }
    }
}
