//! Tests for the sentence splitter.
//! One test per scenario of the sentence-splitting spec runs on the embedded
//! English model.
//! Other tests cover the trainer and the model file on small inputs.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test reads its model with `?` and fails through an assertion."
)]

use std::error::Error;
use std::fmt::Write as _;
use std::time::Instant;

use rstest::rstest;

use super::{Model, train};

type TestResult = Result<(), Box<dyn Error>>;

/// The sentences of `text` under the embedded English model.
fn sentences(text: &str) -> Result<Vec<&str>, Box<dyn Error>> {
    let model = Model::english().map_err(ToString::to_string)?;
    Ok(model
        .split(text)
        .into_iter()
        .filter_map(|range| text.get(range))
        .collect())
}

/// The sentences of `text`, where each pair of backticks encloses a code span
/// that reads as one `x`.
fn code_sentences(text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let model = Model::english().map_err(ToString::to_string)?;
    let mut read = String::new();
    let mut code = Vec::new();
    let mut inside = false;
    for c in text.chars() {
        match (c, inside) {
            ('`', false) => {
                code.push(read.len()..read.len() + 1);
                read.push('x');
                inside = true;
            }
            ('`', true) => inside = false,
            (_, true) => {}
            (_, false) => read.push(c),
        }
    }
    Ok(model
        .split_code(&read, &code)
        .into_iter()
        .filter_map(|range| read.get(range).map(str::to_owned))
        .collect())
}

#[test]
fn two_plain_sentences() -> TestResult {
    assert_eq!(
        sentences("The build passed. Ship it now!")?,
        ["The build passed.", "Ship it now!"]
    );
    Ok(())
}

#[test]
fn a_code_span_begins_a_sentence_after_a_full_stop() -> TestResult {
    assert_eq!(
        code_sentences("The step needs a tag. `bun publish` gives it latest.")?,
        ["The step needs a tag.", "x gives it latest."]
    );
    Ok(())
}

#[test]
fn a_full_stop_after_a_code_span_ends_a_sentence() -> TestResult {
    assert_eq!(
        code_sentences("Its hash is `abc123`. hakkiri made no change to it.")?,
        ["Its hash is x.", "hakkiri made no change to it."]
    );
    assert_eq!(
        code_sentences("Use `a`. Then use `b`. `c` is last.")?,
        ["Use x.", "Then use x.", "x is last."]
    );
    Ok(())
}

#[test]
fn a_code_span_after_an_abbreviation_goes_on() -> TestResult {
    assert_eq!(
        code_sentences("Use a flag, e.g. `--tag` or `--dry-run`.")?,
        ["Use a flag, e.g. x or x."]
    );
    Ok(())
}

#[test]
fn a_unit_after_a_number_ends_a_sentence_before_a_capital() -> TestResult {
    assert_eq!(
        sentences("The test takes 92 ms. Tests cover a phrase.")?,
        ["The test takes 92 ms.", "Tests cover a phrase."]
    );
    assert_eq!(
        sentences("It waits 5 ms. then stops.")?,
        ["It waits 5 ms. then stops."]
    );
    assert_eq!(
        sentences("The file takes 2 GiB. The cache takes 3 kHz. Then it stops.")?,
        [
            "The file takes 2 GiB.",
            "The cache takes 3 kHz.",
            "Then it stops."
        ]
    );
    Ok(())
}

#[test]
fn a_word_that_is_no_unit_after_a_number_ends_nothing() -> TestResult {
    assert_eq!(
        sentences("Chapter 2 Dr. Smith spoke.")?,
        ["Chapter 2 Dr. Smith spoke."]
    );
    assert_eq!(
        sentences("Page 5 J. Smith wrote it.")?,
        ["Page 5 J. Smith wrote it."]
    );
    assert_eq!(
        sentences("Ask 2 Ms. Smith about it.")?,
        ["Ask 2 Ms. Smith about it."]
    );
    Ok(())
}

#[test]
fn a_question_inside_a_paragraph() -> TestResult {
    assert_eq!(
        sentences("Does it work? Run the test.")?,
        ["Does it work?", "Run the test."]
    );
    Ok(())
}

#[test]
fn a_title_before_a_name() -> TestResult {
    assert_eq!(
        sentences("Ask Dr. Smith first. She knows.")?,
        ["Ask Dr. Smith first.", "She knows."]
    );
    Ok(())
}

#[test]
fn a_latin_abbreviation_in_the_middle() -> TestResult {
    assert_eq!(
        sentences("Use a list, e.g. a table of flags. Then stop.")?,
        ["Use a list, e.g. a table of flags.", "Then stop."]
    );
    Ok(())
}

#[test]
fn a_version_a_file_and_a_price() -> TestResult {
    assert_eq!(
        sentences("Install v1.2.3 from README.md for 3.50 dollars. Done.")?,
        ["Install v1.2.3 from README.md for 3.50 dollars.", "Done."]
    );
    Ok(())
}

#[test]
fn a_quoted_sentence() -> TestResult {
    assert_eq!(
        sentences(r#"He wrote "Stop." Then he left."#)?,
        [r#"He wrote "Stop.""#, "Then he left."]
    );
    Ok(())
}

#[test]
fn a_closing_bracket_stays_with_its_sentence() -> TestResult {
    assert_eq!(
        sentences("It failed (twice.) Then it passed.")?,
        ["It failed (twice.)", "Then it passed."]
    );
    assert_eq!(sentences("Is it done? ) Yes.")?, ["Is it done? )", "Yes."]);
    Ok(())
}

#[test]
fn a_full_sentence_in_brackets() -> TestResult {
    let text = "Run it twice (the cache needs one pass. The second is fast) and stop.";
    assert_eq!(sentences(text)?, [text]);
    Ok(())
}

#[test]
fn a_pause_inside_a_sentence() -> TestResult {
    let text = "Wait... it works now.";
    assert_eq!(sentences(text)?, [text]);
    Ok(())
}

#[test]
fn an_ellipsis_before_a_capital_may_end_a_sentence() -> TestResult {
    assert_eq!(
        sentences("The build passed... The tests did not.")?,
        ["The build passed...", "The tests did not."]
    );
    Ok(())
}

#[test]
fn text_with_no_word_has_no_sentence() -> TestResult {
    assert_eq!(sentences("")?, Vec::<&str>::new());
    // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
    assert_eq!(sentences(" \n\t ")?, Vec::<&str>::new());
    Ok(())
}

#[test]
fn ranges_have_no_outer_whitespace() -> TestResult {
    assert_eq!(
        // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
        sentences("  One two.\n\nThree four.  ")?,
        ["One two.", "Three four."]
    );
    Ok(())
}

#[test]
fn the_embedded_model_is_read_and_is_in_file_order() -> TestResult {
    let model = Model::english().map_err(ToString::to_string)?;
    assert!(
        model.abbreviations().contains("dr"),
        "the English model knows `dr`"
    );
    assert_eq!(
        model.to_tsv(),
        include_str!("../../data/splitter/en.tsv"),
        "the embedded file is the sorted text of its own model"
    );
    Ok(())
}

/// A corpus where `mr.` is always an abbreviation and `Smith` follows it.
fn corpus() -> String {
    // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
    "Mr. Smith went home. He slept well. Then Mr. Smith woke up.\n\n".repeat(200)
}

#[test]
fn training_finds_an_abbreviation_and_splits_with_it() {
    let text = corpus();
    let trained = train(&[&text]);
    assert!(trained.model.abbreviations().contains("mr"));
    let spoken = "Ask Mr. Smith now. Go.";
    let found: Vec<&str> = trained
        .model
        .split(spoken)
        .into_iter()
        .filter_map(|range| spoken.get(range))
        .collect();
    assert_eq!(found, ["Ask Mr. Smith now.", "Go."]);
}

#[test]
fn two_training_runs_write_the_same_file() {
    let text = corpus();
    let first = train(&[&text, "More text. Some more."]).model.to_tsv();
    let second = train(&[&text, "More text. Some more."]).model.to_tsv();
    assert_eq!(first, second);
}

#[test]
fn a_model_file_reads_back_as_the_model_it_came_from() -> TestResult {
    let text = corpus();
    let model = train(&[&text]).model;
    assert_eq!(Model::parse(&model.to_tsv())?, model);
    Ok(())
}

#[rstest]
#[case::empty("", "the first line is not `hakkiri-splitter-model 1`")]
#[case::wrong_version(
    "hakkiri-splitter-model\t2\n",
    "the first line is not `hakkiri-splitter-model 1`"
)]
#[case::incomplete_starter(
    // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
    "hakkiri-splitter-model\t1\nstarter\n",
    "line 2: not an abbreviation, collocation, starter or orthography"
)]
#[case::bad_orthography_bits(
    // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
    "hakkiri-splitter-model\t1\northography\tword\t1\n",
    "line 2: the bits select a case that does not exist"
)]
#[case::unknown_kind(
    // ast-grep-ignore: no-escaped-newline (TODO(HKR-081))
    "hakkiri-splitter-model\t1\nnothing\tword\n",
    "line 2: not an abbreviation, collocation, starter or orthography"
)]
fn a_bad_model_file_is_refused(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(Model::parse(input).unwrap_err().to_string(), expected);
}

#[test]
fn a_header_only_model_file_parses() {
    let model = Model::parse("hakkiri-splitter-model\t1\n").unwrap();
    assert_eq!(model.split("Hi."), vec![0..3]);
}

#[test]
fn an_empty_model_still_splits_on_plain_end_marks() {
    let model = Model::default();
    let text = "Aa bb. Cc dd? Ee ff!";
    let found: Vec<&str> = model
        .split(text)
        .into_iter()
        .filter_map(|range| text.get(range))
        .collect();
    assert_eq!(found, ["Aa bb.", "Cc dd?", "Ee ff!"]);
}

/// Sentences of every shape the rules treat: abbreviations, brackets, quotes,
/// ellipses and end marks.
const MIXED: &str =
    "Ask Dr. Smith (e.g. the first one. Or the last) now. Does it work? Wait... Yes! \"Stop.\" ";

#[test]
fn a_50000_character_paragraph_splits() -> TestResult {
    let model = Model::english().map_err(ToString::to_string)?;
    let text = MIXED.repeat(50_000 / MIXED.len() + 1);
    assert!(text.len() >= 50_000);
    let start = Instant::now();
    let found = model.split(&text);
    eprintln!(
        "{} characters, {} sentences, {:?}",
        text.len(),
        found.len(),
        start.elapsed()
    );
    assert!(found.len() > 100);
    Ok(())
}

#[test]
fn a_50000_character_run_with_no_space_is_one_sentence() -> TestResult {
    let model = Model::english().map_err(ToString::to_string)?;
    for text in [
        "a.".repeat(25_000),
        "(".repeat(50_000),
        "((a.)b".repeat(8_000),
        "...".repeat(17_000),
    ] {
        assert_eq!(model.split(&text).len(), 1);
    }
    Ok(())
}

#[test]
fn a_60000_line_input_splits() -> TestResult {
    let model = Model::english().map_err(ToString::to_string)?;
    let mut text = String::new();
    for line in 0..60_000 {
        writeln!(text, "Line {line} ends here. Does the next one?")?;
    }
    let start = Instant::now();
    let found = model.split(&text);
    eprintln!(
        "{} lines, {} sentences, {:?}",
        text.lines().count(),
        found.len(),
        start.elapsed()
    );
    assert!(found.len() >= 60_000);
    Ok(())
}

#[test]
fn a_list_number_ends_nothing() -> TestResult {
    assert_eq!(
        sentences("Steps: 1. Install it. 2. Run it.")?,
        ["Steps: 1. Install it.", "2. Run it."]
    );
    assert_eq!(
        sentences("1. First do this. 2. Then do that.")?,
        ["1. First do this.", "2. Then do that."]
    );
    Ok(())
}

#[test]
fn a_date_is_no_list_number() -> TestResult {
    assert_eq!(
        code_sentences("2026-09-29. `mise run verify` passes.")?,
        ["2026-09-29.", "x passes."]
    );
    assert_eq!(
        sentences("2026-09-29. The build passed.")?,
        ["2026-09-29.", "The build passed."]
    );
    Ok(())
}

#[test]
fn a_chain_of_initials_goes_on() -> TestResult {
    assert_eq!(
        sentences("J. R. R. Tolkien wrote books. Many people read them.")?,
        ["J. R. R. Tolkien wrote books.", "Many people read them."]
    );
    Ok(())
}

#[test]
fn spaced_periods_are_one_ellipsis() -> TestResult {
    let text = "Wait . . . it works now.";
    assert_eq!(sentences(text)?, [text]);
    Ok(())
}

#[test]
fn versus_ends_no_sentence() -> TestResult {
    assert_eq!(
        sentences("Rust 1.99 vs. Go 1.25 differ.")?,
        ["Rust 1.99 vs. Go 1.25 differ."]
    );
    assert_eq!(
        sentences("It uses 5 vs. 6 workers. Then it stops.")?,
        ["It uses 5 vs. 6 workers.", "Then it stops."]
    );
    assert_eq!(
        sentences("Rust vs. Go differ in speed.")?,
        ["Rust vs. Go differ in speed."]
    );
    Ok(())
}
