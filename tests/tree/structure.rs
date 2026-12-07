//! Split integration tests for `tree`.

use super::*;

#[test]
fn a_quote_or_a_list_item_reads_as_its_content() -> TestResult {
    let fixture = load("quote-paragraph.md")?;
    let quotes = fixture.texts(Scope::Blockquote);
    assert_eq!(quotes.len(), 4);
    let lists = fixture.texts(Scope::List);
    assert_eq!(lists.len(), 3);
    for text in quotes.iter().chain(&lists) {
        for line in text.lines() {
            assert!(!line.starts_with(['>', '-', ' ']), "{line:?} keeps syntax");
        }
    }
    for container in fixture
        .nodes(Scope::Blockquote)
        .into_iter()
        .chain(fixture.nodes(Scope::List))
    {
        let first = container.segments.first().ok_or("no segment")?;
        let last = container.segments.last().ok_or("no segment")?;
        assert_eq!(container.span, first.start..last.end);
    }
    Ok(())
}

#[test]
fn a_node_records_whether_it_is_first_in_its_container() -> TestResult {
    for (source, expected) in FIRST_CASES {
        let wanted: Vec<(String, bool)> = expected
            .iter()
            .map(|(text, first)| ((*text).to_owned(), *first))
            .collect();
        assert_eq!(firsts(source)?, wanted, "{source:?}");
    }
    Ok(())
}

#[test]
fn a_rust_fence_gives_its_comment_nodes_their_language() -> TestResult {
    let source = indoc! {"
        Intro.

        ```rust
        // A very good start.
        let x = 1;
        ```
    "};
    let fixture = Fixture {
        source: source.to_owned(),
        tree: parse(Language::Markdown, source)?,
    };
    let comments = fixture.nodes(Scope::CommentLine);
    let [comment] = comments.as_slice() else {
        return Err(format!("expected one comment node: {comments:?}").into());
    };
    assert_eq!(&source[comment.span.clone()], "// A very good start.");
    assert_eq!(comment.language.map(|language| language.name), Some("Rust"));
    let mut found = Vec::new();
    for root in &fixture.tree.roots {
        languages(root, &mut found);
    }
    assert_eq!(
        found,
        [
            (Scope::Raw, None),
            (Scope::Paragraph, None),
            (Scope::CommentLine, Some("Rust")),
            (Scope::Paragraph, Some("Rust")),
        ]
    );
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        ["Intro.", "A very good start."]
    );
    Ok(())
}

#[test]
fn a_fence_in_a_list_item_has_the_bytes_of_the_file() -> TestResult {
    let source = indoc! {"
        - Item.

           ```rust
           /* A very
              good start. */
           ```
    "};
    let fixture = Fixture {
        source: source.to_owned(),
        tree: parse(Language::Markdown, source)?,
    };
    let comments = fixture.nodes(Scope::CommentBlock);
    let [comment] = comments.as_slice() else {
        return Err(format!("expected one comment node: {comments:?}").into());
    };
    assert_eq!(
        &source[comment.span.clone()],
        indoc! {"
            /* A very
                  good start. */"}
    );
    assert_eq!(fixture.texts(Scope::Paragraph).len(), 2);
    Ok(())
}
