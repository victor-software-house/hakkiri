//! Tests for the dictionary reader: the scenarios of the spelling spec that
//! need no rule, and a comparison with Vale.
//!
//! `tests/fixtures/dictionary/vale.tsv` stores a word and `1` or `0` a line:
//! whether Vale's `en_US-web` accepts it, from Vale at `66bbb85` run in Go.
//! The words are every 50th entry of the dictionary and variants of it.
//! Variants come in other cases, with an ending, with a period, hyphenated, and
//! misspelt.
//! Hand-written numbers, units and ordinals are included too.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test reads its dictionary with `?` and fails through an assertion."
)]

use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::time::{Duration, Instant};

use ctl_core::indoc;
use rstest::rstest;

use super::{Dictionary, DictionaryError};
use crate::fixture;

type TestResult = Result<(), Box<dyn Error>>;

/// The English dictionary.
fn english() -> Result<&'static Dictionary, Box<dyn Error>> {
    Ok(Dictionary::english().map_err(ToString::to_string)?)
}

/// Whether the English dictionary accepts `word`, with no word list.
fn accepts(word: &str) -> Result<bool, Box<dyn Error>> {
    Ok(english()?.spell(word, &HashSet::new()))
}

#[rstest]
#[case::receive("receive")]
#[case::github("GitHub")]
#[case::mail("mail")]
#[case::color("color")]
fn words_of_the_dictionary_and_names(#[case] word: &str) -> TestResult {
    assert!(accepts(word)?, "{word}");
    Ok(())
}

#[test]
fn a_word_it_lacks_is_refused() -> TestResult {
    assert!(!accepts("blorft")?);
    Ok(())
}

#[test]
fn an_affix_flag_makes_four_forms() -> TestResult {
    let mut forms = english()?.expand("utilize", "DSG")?;
    forms.sort();
    assert_eq!(forms, ["utilize", "utilized", "utilizes", "utilizing"]);
    Ok(())
}

#[test]
fn a_flag_that_names_no_class_is_refused() -> TestResult {
    assert_eq!(
        english()?.expand("run", "\u{1}").err(),
        Some(DictionaryError::UnknownFlag {
            flag: "\u{1}".to_owned()
        })
    );
    Ok(())
}

#[test]
fn a_word_list_adds_words() -> TestResult {
    let listed = HashSet::from(["hakkiri".to_owned()]);
    assert!(english()?.spell("hakkiri", &listed));
    assert!(!english()?.spell("hakkiri", &HashSet::new()));
    Ok(())
}

#[test]
fn a_curly_apostrophe_reads_as_a_straight_one() -> TestResult {
    assert_eq!(english()?.convert("don\u{2019}t"), "don't");
    assert!(accepts("don\u{2019}t")?);
    Ok(())
}

#[test]
fn the_one_spelling_in_another_case() -> TestResult {
    assert_eq!(
        english()?.recase("github", &HashSet::new()),
        Some("GitHub".to_owned())
    );
    Ok(())
}

#[test]
fn accepts_what_vale_accepts() -> TestResult {
    let fixture = fs::read_to_string(fixture::path("tests/fixtures/dictionary/vale.tsv"))?;
    let mut checked = 0;
    let mut wrong = Vec::new();
    for line in fixture.lines() {
        let (word, vale) = line.split_once('\t').ok_or("a line has no tab")?;
        if accepts(word)? != (vale == "1") {
            wrong.push(word);
        }
        checked += 1;
    }
    assert!(checked > 5000, "{checked} words");
    assert_eq!(wrong, Vec::<&str>::new());
    Ok(())
}

#[test]
fn a_character_set_other_than_utf8_or_latin1_is_refused() {
    let aff = b"SET KOI8-R\n";
    assert_eq!(
        Dictionary::parse(aff, b"0\n").err(),
        Some(DictionaryError::Charset {
            set: "KOI8-R".to_owned()
        })
    );
}

#[test]
fn a_latin1_dictionary_reads() -> TestResult {
    let aff = b"SET ISO8859-1\n";
    let dic = [&b"1"[..], b"r\xe9sum\xe9", b""].join(&b'\n');
    let dictionary = Dictionary::parse(aff, &dic)?;
    assert!(dictionary.spell("r\u{e9}sum\u{e9}", &HashSet::new()));
    Ok(())
}

#[test]
fn flags_of_a_latin1_file_are_single_characters() -> TestResult {
    // No `SET`, and bytes that are not UTF-8, so the files read as Latin-1:
    // `\xe9` is `é` and `\xe8` is `è`. Read as UTF-8 bytes, both start with the
    // byte `0xC3` and one rule would replace the other.
    let aff = [
        &b"SFX \xe9 Y 1"[..],
        b"SFX \xe9 0 s .",
        b"SFX \xe8 Y 1",
        b"SFX \xe8 0 x .",
        b"",
    ]
    .join(&b'\n');
    let dic = [&b"2"[..], b"cat/\xe9", b"dog/\xe8", b""].join(&b'\n');
    let dictionary = Dictionary::parse(&aff, &dic)?;
    let none = HashSet::new();
    assert!(dictionary.spell("cats", &none));
    assert!(dictionary.spell("dogx", &none));
    assert!(!dictionary.spell("catx", &none));
    assert!(!dictionary.spell("dogs", &none));
    Ok(())
}

#[test]
fn a_rule_whose_strip_text_is_not_on_the_word_makes_nothing() -> TestResult {
    let aff = indoc! {"
        SFX A Y 1
        SFX A y ies .
    "};
    let dic = indoc! {"
        2
        cat/A
        fly/A
    "};
    let dictionary = Dictionary::parse(aff.as_bytes(), dic.as_bytes())?;
    assert_eq!(dictionary.expand("cat", "A")?, ["cat"]);
    assert_eq!(dictionary.expand("fly", "A")?, ["fly", "flies"]);
    assert!(!dictionary.spell("caties", &HashSet::new()));
    Ok(())
}

#[test]
fn a_long_hyphenated_word_is_checked_in_polynomial_time() -> TestResult {
    let dictionary = english()?;
    // The best of five runs of each, so a pause on a shared machine does not
    // fail correct code.
    let best = |parts: usize| {
        let word = format!("{}zq", "zq-".repeat(parts));
        let mut best = Duration::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            assert!(!dictionary.spell(&word, &HashSet::new()));
            best = best.min(start.elapsed());
        }
        best
    };
    let twenty = best(20);
    let forty = best(40);
    eprintln!("20 parts: {twenty:?}, 40 parts: {forty:?}");
    // Twice the parts cost eight times as much with one check of each part
    // and depth; 24 leaves room for noise. Without it, the time grows past
    // any such bound.
    assert!(
        forty < twenty.max(Duration::from_micros(200)) * 24,
        "40 parts took {forty:?}, 20 took {twenty:?}"
    );
    Ok(())
}
