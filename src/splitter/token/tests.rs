//! Tests for token splitting.

use ctl_core::indoc;

use super::{Gap, Mark, tokens};

fn marks(text: &str) -> Vec<(&str, Mark)> {
    tokens(text, &[])
        .into_iter()
        .map(|token| (token.word, token.mark))
        .collect()
}

#[test]
fn reads_each_end_mark() {
    assert_eq!(
        marks("Stop. Why? Go! Wait... Hm… ok"),
        [
            ("Stop.", Mark::Period),
            ("Why", Mark::Strong),
            ("Go", Mark::Strong),
            ("Wait", Mark::Ellipsis),
            ("Hm", Mark::Ellipsis),
            ("ok", Mark::None),
        ]
    );
}

#[test]
fn drops_quotes_brackets_and_emphasis() {
    assert_eq!(
        marks(r#"He said "Stop." (see **Note.**) done"#),
        [
            ("He", Mark::None),
            ("said", Mark::None),
            ("Stop.", Mark::Period),
            ("see", Mark::None),
            ("Note.", Mark::Period),
            ("done", Mark::None),
        ]
    );
}

#[test]
fn a_comma_after_a_mark_keeps_the_sentence_going() {
    let found = tokens("etc., and more", &[]);
    assert_eq!(found[0].word, "etc.");
    assert!(found[0].internal_after);
    assert!(!found[1].internal_after);
}

#[test]
fn counts_line_and_paragraph_starts() {
    let found = tokens(
        indoc! {"
            one
            two

            three four"},
        &[],
    );
    let gaps: Vec<_> = found.iter().map(|token| token.gap).collect();
    assert_eq!(
        gaps,
        [Gap::Paragraph, Gap::Line, Gap::Paragraph, Gap::Space]
    );
}

#[test]
fn a_token_with_no_space_keeps_its_inner_marks() {
    assert_eq!(marks("v1.2.3 README.md 3.50"), {
        [
            ("v1.2.3", Mark::None),
            ("README.md", Mark::None),
            ("3.50", Mark::None),
        ]
    });
}
