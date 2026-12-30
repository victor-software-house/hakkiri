//! The features of one word: what the perceptron scores.
//!
//! A port of the `runes` template of `internal/perceptron/features.go` in
//! [prose] at `b33e60d`, the template the English model was trained with.
//!
//! [prose]: https://github.com/jdkato/prose/blob/b33e60dbff0492289b227f3681120ac057d8131b/internal/perceptron/features.go
use std::borrow::Cow;

use crate::case;

/// The context word before the first word of a sentence.
pub(super) const START: &str = "-START-";
/// The context word two before the first word of a sentence.
pub(super) const START2: &str = "-START2-";
/// The context word after the last word of a sentence.
pub(super) const END: &str = "-END-";
/// The context word two after the last word of a sentence.
pub(super) const END2: &str = "-END2-";

/// The form of `word` the perceptron reads around the word it tags.
///
/// A word with a hyphen inside is `!HYPHEN`.
/// A number of four digits is `!YEAR`.
/// Any other word that starts with a digit is `!DIGITS`.
/// Every other word is in lower case.
pub(super) fn normalize(word: &str) -> Cow<'_, str> {
    let Some(first) = word.chars().next() else {
        return Cow::Borrowed("");
    };
    match (
        first != '-' && word.contains('-'),
        word.len() == 4 && is_decimal_integer(word),
        first.is_ascii_digit(),
    ) {
        (true, _, _) => Cow::Borrowed("!HYPHEN"),
        (false, true, _) => Cow::Borrowed("!YEAR"),
        (false, false, true) => Cow::Borrowed("!DIGITS"),
        (false, false, false)
            if word
                .bytes()
                .all(|byte| byte.is_ascii() && !byte.is_ascii_uppercase()) =>
        {
            Cow::Borrowed(word)
        }
        (false, false, false) => Cow::Owned(case::lower_str(word)),
    }
}

/// Whether `word` is an optional sign and then digits.
fn is_decimal_integer(word: &str) -> bool {
    let digits = word.strip_prefix(['+', '-']).unwrap_or(word);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// The shape of `word`: `d` for digits only, `p` for punctuation only, `o` for
/// anything else without letters, `XX`, `xx`, `Xx` and `xX` for letters.
///
/// Go reads the Unicode categories of upper and lower case letters, decimal
/// digits, punctuation and symbols. This reads the properties Rust has, which
/// differ for a few characters such as `²`.
fn shape(word: &str) -> &'static str {
    let (mut upper, mut lower_count, mut digit, mut punct) = (0_usize, 0_usize, 0_usize, 0_usize);
    for c in word.chars() {
        match c {
            c if c.is_uppercase() => upper += 1,
            c if c.is_lowercase() => lower_count += 1,
            c if c.is_numeric() => digit += 1,
            c if !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control() => punct += 1,
            _ => {}
        }
    }
    match (upper, lower_count, digit, punct) {
        (0, 0, 1.., _) => "d",
        (0, 0, 0, 1..) => "p",
        (0, 0, 0, 0) => "o",
        (_, 0, _, _) => "XX",
        (0, _, _, _) => "xx",
        (1, _, _, _) if word.chars().next().is_some_and(char::is_uppercase) => "Xx",
        _ => "xX",
    }
}

/// The last `count` characters of `word`.
fn suffix(word: &str, count: usize) -> &str {
    let Some(back) = count.checked_sub(1) else {
        return "";
    };
    word.char_indices()
        .rev()
        .nth(back)
        .and_then(|(at, _)| word.get(at..))
        .unwrap_or(word)
}

/// The first `count` characters of `word`.
fn prefix(word: &str, count: usize) -> &str {
    word.char_indices()
        .nth(count)
        .and_then(|(at, _)| word.get(..at))
        .unwrap_or(word)
}

/// The context word `offset` places from the one at `at`.
fn around<'a>(context: &'a [Cow<'_, str>], at: usize, offset: isize) -> &'a str {
    at.checked_add_signed(offset)
        .and_then(|index| context.get(index))
        .map_or("", AsRef::as_ref)
}

/// The sentence context and prior tags around one word to score.
pub(super) struct Window<'c, 'w> {
    /// Every word of the sentence in normal form, padded with two sentinels at
    /// each end.
    pub(super) context: &'c [Cow<'w, str>],
    /// The index of the word in `context`.
    pub(super) at: usize,
    /// The word as written.
    pub(super) word: &'w str,
    /// The tag of the word before it.
    pub(super) previous: &'w str,
    /// The tag of the word two before it.
    pub(super) before: &'w str,
}

/// Writes `<tag><part>` into `buf` and passes the slice to `visit`.
fn emit_one(buf: &mut Vec<u8>, tag: u8, part: &str, visit: &mut impl FnMut(&[u8])) {
    buf.clear();
    buf.push(tag);
    buf.extend_from_slice(part.as_bytes());
    visit(buf);
}

/// Writes `<tag><first> <second>` into `buf` and passes the slice to `visit`.
fn emit_pair(buf: &mut Vec<u8>, tag: u8, first: &str, second: &str, visit: &mut impl FnMut(&[u8])) {
    buf.clear();
    buf.push(tag);
    buf.extend_from_slice(first.as_bytes());
    buf.push(b' ');
    buf.extend_from_slice(second.as_bytes());
    visit(buf);
}

/// Streams the twenty `runes` features for `window` into `buf` and passes each
/// feature key to `visit`.
pub(super) fn for_each(window: &Window<'_, '_>, buf: &mut Vec<u8>, mut visit: impl FnMut(&[u8])) {
    let around = |offset: isize| around(window.context, window.at, offset);
    let word = window.word;
    let previous = window.previous;
    let before = window.before;
    let ending = suffix(word, 3);
    let current = around(0);
    let prev_word = around(-1);
    let next_word = around(1);

    visit(b"a");
    emit_one(buf, b'b', ending, &mut visit);
    emit_one(buf, b'c', prefix(word, 1), &mut visit);
    emit_one(buf, b'd', previous, &mut visit);
    emit_one(buf, b'e', before, &mut visit);
    emit_pair(buf, b'f', previous, before, &mut visit);
    emit_one(buf, b'g', current, &mut visit);
    emit_pair(buf, b'h', previous, current, &mut visit);
    emit_one(buf, b'i', prev_word, &mut visit);
    emit_one(buf, b'j', suffix(prev_word, 3), &mut visit);
    emit_one(buf, b'k', around(-2), &mut visit);
    emit_one(buf, b'l', next_word, &mut visit);
    emit_one(buf, b'm', suffix(next_word, 3), &mut visit);
    emit_one(buf, b'n', around(2), &mut visit);
    emit_one(buf, b'o', suffix(word, 2), &mut visit);
    emit_one(buf, b'p', suffix(word, 4), &mut visit);
    emit_one(buf, b'q', prefix(word, 2), &mut visit);
    emit_one(buf, b'r', prefix(word, 3), &mut visit);
    emit_one(buf, b's', shape(word), &mut visit);
    emit_pair(buf, b't', previous, ending, &mut visit);
}
