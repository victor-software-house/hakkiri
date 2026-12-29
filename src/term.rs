//! A vocabulary term shown in the case of the text it replaced.
//!
//! A port of `recaseToTerm` and its helpers in `substitution.go` of [Vale] at
//! `66bbb85`. A term that is a pattern, such as `colou?r`, is listed as the
//! spellings it matches. The one that equals the observed text without regard
//! to case is shown.
//!
//! [Vale]: https://github.com/vale-cli/vale/blob/66bbb85a1a78a5b5497331e04d4033357caced4d/internal/check/substitution.go

#[cfg(test)]
mod tests;

use std::{iter::Peekable, str::Chars};

/// The most spellings a term may list; past it a term is not one word
/// spelled several ways.
const MAX_EXPANSIONS: usize = 64;

/// `term` with the literal text of the pattern lowercased and the rest as
/// written.
/// The rest is an escape such as `\W`, `\p{Lu}`, `\pL` or `\x{41}`.
/// It can also be the name of a capture group and of a backreference to it, or
/// a flag group such as `(?U)`.
///
/// Vale lowercases the whole pattern, so `\W` becomes `\w` and the term means
/// something else. hakkiri leaves the escapes alone.
pub(crate) fn lowercase_literals(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    let mut chars = term.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                let Some(escaped) = chars.next() else { break };
                out.push(escaped);
                escape(escaped, &mut chars, &mut out);
            }
            '(' => {
                out.push(c);
                group(&mut chars, &mut out);
            }
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// The characters of an escape after its letter `escaped`, copied as written:
/// `\pL`, `\p{Lu}`, `\x{41}` and `\k<Name>`, `\k'Name'` and `\k{Name}`.
fn escape(escaped: char, chars: &mut Peekable<Chars<'_>>, out: &mut String) {
    match (escaped, chars.peek().copied()) {
        ('p' | 'P', Some(next)) if next.is_alphabetic() => out.extend(chars.next()),
        ('p' | 'P' | 'x' | 'u' | 'U' | 'k', Some('{')) => copy_through(chars, out, '}'),
        ('k', Some('<')) => copy_through(chars, out, '>'),
        ('k', Some('\'')) => copy_through(chars, out, '\''),
        _ => {}
    }
}

/// The characters of a group after its `(`, copied as written when they name
/// the group, refer to one or set flags: `(?P<Name>`, `(?<Name>`, `(?'Name'`,
/// `(?P=Name)`, `(?i)`, `(?-i:` and `(?U)`.
fn group(chars: &mut Peekable<Chars<'_>>, out: &mut String) {
    if chars.peek() != Some(&'?') {
        return;
    }
    let rest: String = chars.clone().take(4).collect();
    match rest.as_str() {
        text if text.starts_with("?P<") => {
            out.extend(chars.by_ref().take(3));
            copy_until(chars, out, '>');
        }
        text if text.starts_with("?P=") => {
            out.extend(chars.by_ref().take(3));
            copy_until(chars, out, ')');
        }
        text if text.starts_with("?<") && !text.starts_with("?<=") && !text.starts_with("?<!") => {
            out.extend(chars.by_ref().take(2));
            copy_until(chars, out, '>');
        }
        text if text.starts_with("?'") => {
            out.extend(chars.by_ref().take(2));
            copy_until(chars, out, '\'');
        }
        text if text
            .chars()
            .nth(1)
            .is_some_and(|flag| flag.is_ascii_alphabetic() || flag == '-') =>
        {
            out.extend(chars.by_ref().take(1));
            while let Some(&flag) = chars.peek() {
                if !(flag.is_ascii_alphabetic() || flag == '-') {
                    break;
                }
                out.extend(chars.next());
            }
        }
        _ => {}
    }
}

/// The opening character the iterator is at, and every character after it
/// through `close`, copied as written.
fn copy_through(chars: &mut Peekable<Chars<'_>>, out: &mut String, close: char) {
    out.extend(chars.next());
    copy_until(chars, out, close);
}

/// Every character through `close`, copied as written.
fn copy_until(chars: &mut Peekable<Chars<'_>>, out: &mut String, close: char) {
    for inner in chars.by_ref() {
        out.push(inner);
        if inner == close {
            break;
        }
    }
}

/// `term` in the spelling that equals `observed` without regard to case, when
/// one of the spellings the term lists does, and `term` itself otherwise.
///
/// Runs of white space in `observed` count as one space.
pub(crate) fn recase_to_term(term: &str, observed: &str) -> String {
    let unwrapped = observed.split_whitespace().collect::<Vec<_>>().join(" ");
    let folded = unwrapped.to_lowercase();
    spellings(term)
        .into_iter()
        .find(|candidate| candidate.to_lowercase() == folded)
        .unwrap_or_else(|| term.to_owned())
}

/// The spellings of `term`: every one a finite pattern matches, or the literal
/// characters of any other pattern in order, or none.
fn spellings(term: &str) -> Vec<String> {
    if let Some(found) = enumerate(term) {
        return found;
    }
    let skeleton = skeleton(term);
    if skeleton.is_empty() { Vec::new() } else { vec![skeleton] }
}

/// Whether an alternation sits at the top level or inside parentheses.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Nesting {
    TopLevel,
    Nested,
}

/// Every spelling a pattern can match, such as `OAuth2?` giving `OAuth2` and
/// `OAuth`, or `None` when the pattern is not a finite set.
fn enumerate(pattern: &str) -> Option<Vec<String>> {
    let runes: Vec<char> = pattern.chars().collect();
    let (spellings, next) = alternation(&runes, 0, Nesting::TopLevel)?;
    (next == runes.len() && !spellings.is_empty()).then_some(spellings)
}

/// The spellings of the alternation read from `at`, and where it ends. A
/// nested one ends at its closing bracket.
fn alternation(runes: &[char], mut at: usize, nesting: Nesting) -> Option<(Vec<String>, usize)> {
    let mut branches: Vec<String> = Vec::new();
    let mut current = vec![String::new()];
    while let Some(&rune) = runes.get(at) {
        let mut atom: Vec<String>;
        match rune {
            ')' => {
                if nesting == Nesting::TopLevel {
                    return None;
                }
                branches.extend(current);
                return Some((branches, at + 1));
            }
            '|' => {
                branches.extend(current);
                current = vec![String::new()];
                at += 1;
                continue;
            }
            '(' => {
                let mut start = at + 1;
                if runes.get(start) == Some(&'?') && runes.get(start + 1) == Some(&':') {
                    start += 2;
                } else if runes.get(start) == Some(&'?') {
                    return None;
                }
                let (inner, next) = alternation(runes, start, Nesting::Nested)?;
                atom = inner;
                at = next;
            }
            '\\' => {
                let escaped = *runes.get(at + 1)?;
                if escaped.is_alphabetic() || escaped.is_numeric() {
                    return None;
                }
                atom = vec![escaped.to_string()];
                at += 2;
            }
            '[' | ']' | '{' | '}' | '.' | '*' | '+' | '^' | '$' => return None,
            other => {
                atom = vec![other.to_string()];
                at += 1;
            }
        }
        match runes.get(at) {
            Some('?') => {
                atom.push(String::new());
                at += 1;
            }
            Some('*' | '+' | '{') => return None,
            _ => {}
        }
        if current.len() * atom.len() > MAX_EXPANSIONS {
            return None;
        }
        current = current
            .iter()
            .flat_map(|prefix| atom.iter().map(move |suffix| format!("{prefix}{suffix}")))
            .collect();
    }
    if nesting == Nesting::Nested {
        return None;
    }
    branches.extend(current);
    Some((branches, at))
}

/// The literal characters of `pattern`, in order, or nothing when it uses a
/// construct that has no single fixed text.
/// Those constructs are a character class, a group, an alternation, a wildcard
/// and a repeat.
/// A `?` after a character keeps it.
fn skeleton(pattern: &str) -> String {
    let runes: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while let Some(&rune) = runes.get(at) {
        match rune {
            '\\' => {
                let Some(&escaped) = runes.get(at + 1) else {
                    return String::new();
                };
                out.push(escaped);
                at += 1;
            }
            '?' => {}
            '[' | ']' | '(' | ')' | '{' | '}' | '|' | '.' | '*' | '+' | '^' | '$' => {
                return String::new();
            }
            other => out.push(other),
        }
        at += 1;
    }
    out
}
