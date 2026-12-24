//! Indents multiline YAML blocks for test fixtures.

/// Prefixes each line of `text` with two spaces and a trailing newline.
pub(crate) fn two(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    for line in text.lines() {
        out.push_str("  ");
        out.push_str(line);
        out.push('\n');
    }
    out
}
