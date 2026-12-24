//! Whether a file was written by a tool, which marks it in a comment at the
//! top.

use hakkiri::Language;

/// How many lines at the top of a file may contain the marker.
const LINES: usize = 12;

/// The word that marks a generated file.
const MARKER: &str = "@generated";

/// How a language opens a line comment, and opens and closes a block comment.
struct Comments {
    line: Option<&'static str>,
    block: Option<(&'static str, &'static str)>,
}

impl Comments {
    const fn of(language: Language) -> Self {
        match language {
            Language::Rust
            | Language::TypeScript
            | Language::Tsx
            | Language::JavaScript
            | Language::Go
            | Language::Swift => Self {
                line: Some("//"),
                block: Some(("/*", "*/")),
            },
            Language::Yaml | Language::Toml | Language::Shell => Self {
                line: Some("#"),
                block: None,
            },
            Language::Markdown => Self {
                line: None,
                block: Some(("<!--", "-->")),
            },
            Language::Mdx => Self {
                line: None,
                block: Some(("{/*", "*/}")),
            },
            Language::Text => Self {
                line: None,
                block: None,
            },
        }
    }

    /// The comment that opens `text` and the text after it, or `None` when
    /// `text` opens with something else.
    /// A block comment that does not end takes the rest of the text.
    fn split<'a>(&self, text: &'a str) -> Option<(&'a str, &'a str)> {
        if self.line.is_some_and(|open| text.starts_with(open)) {
            return Some(text.split_once('\n').unwrap_or((text, "")));
        }
        let (open, close) = self.block?;
        let body = text.strip_prefix(open)?;
        Some(body.split_once(close).unwrap_or((body, "")))
    }
}

/// Whether the file in `language` that starts with the bytes `head` has the
/// marker in its header.
///
/// The header is the comments of the first lines, up to the first content that
/// is no comment.
///
/// The `#!` line of a script is skipped.
pub(super) fn is_generated(language: Language, head: &[u8]) -> bool {
    let raw = String::from_utf8_lossy(head);
    let text: &str = &raw;
    let end = text
        .match_indices('\n')
        .nth(LINES - 1)
        .map_or(text.len(), |(at, _)| at);
    let comments = Comments::of(language);
    let mut rest = text.get(..end).unwrap_or(text);
    // `#![` opens an attribute of a Rust file, which is content.
    if comments.line.is_some() && rest.starts_with("#!") && !rest.starts_with("#![") {
        rest = rest.split_once('\n').map_or("", |(_, after)| after);
    }
    while let Some((comment, after)) = comments.split(rest.trim_start()) {
        if has_marker(comment) {
            return true;
        }
        rest = after;
    }
    false
}

/// Whether `comment` contains the marker as a word of its own.
fn has_marker(comment: &str) -> bool {
    let in_word = |c: char| c.is_alphanumeric() || c == '_';
    comment.match_indices(MARKER).any(|(at, _)| {
        comment
            .get(..at)
            .is_none_or(|before| !before.ends_with(in_word))
            && comment
                .get(at + MARKER.len()..)
                .is_none_or(|after| !after.starts_with(in_word))
    })
}

#[cfg(test)]
mod tests;
