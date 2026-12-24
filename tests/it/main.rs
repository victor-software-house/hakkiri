//! Tests for `hakkiri`, linked into one binary.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

mod common;

mod affix;
mod alerts;
mod builtin_repetition;
mod capitalization;
mod check;
mod code_span_size;
mod comment_controls;
mod comment_languages;
mod conditional;
mod consistency;
mod formula;
mod front_matter;
mod html_parity;
mod ignores;
mod long_inputs;
mod markdown_corpus;
mod markup_differences;
mod math;
mod metric;
mod operator_docs;
mod package_fetch;
mod package_settings;
mod parity;
mod readability;
mod readability_check;
mod repetition;
mod rule_parameters;
mod rule_setting;
mod rules;
mod scope_parity;
mod select;
mod sentence_differences;
mod sequence;
mod sequence_forms;
mod spelling;
mod spelling_parity;
mod splitter_eval;
mod surface;
mod test_command;
mod tree;
mod vale_spelling;
mod vale_styles;
mod vocabularies;
mod vocabulary_rules;
mod yaml_vocabularies;
