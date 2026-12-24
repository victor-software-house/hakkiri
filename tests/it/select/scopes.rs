//! Split integration tests for `select`.

use super::*;

#[test]
fn a_name_of_the_language() -> TestResult {
    let found = blocks(&["text.comment.rust"], "a.rs", "// A marker.\n")?;
    assert_eq!(found.len(), 1);
    Ok(())
}

#[rstest]
#[case::rust("a.rs")]
#[case::js("a.js")]
fn a_scope_name_that_ends_like_a_language(#[case] file: &str) -> TestResult {
    let found = blocks(&["text.comment.line"], file, "// A marker.\n")?;
    assert_eq!(found.len(), 1, "{file}");
    Ok(())
}

#[test]
fn a_piece_that_names_no_language() {
    let refused = Selector::parse(&["text.nolang".to_owned()]);
    assert_eq!(
        refused.map_err(|error| error.to_string()),
        Err("`text.nolang` is not a scope hakkiri defines".to_owned())
    );
}

#[test]
fn an_inline_exclusion_blanks_the_element() -> TestResult {
    let source = "See marker and [marker](https://x.example).\n";
    let found = blocks(&["text & ~link"], "a.md", source)?;
    assert_eq!(texts(&found), ["See marker and       ."]);
    let text = &found[0].text;
    let first = text.as_str().find("marker").ok_or("no marker")?;
    // Line 1, column 5: the offset is 4.
    assert_eq!(text.file_offset(first), Some(4));
    assert_eq!(text.as_str().matches("marker").count(), 1);
    Ok(())
}

#[test]
fn a_phrase_reads_across_markup() -> TestResult {
    let found = blocks(
        &["text"],
        "a.md",
        "A **bold** [link](https://a.example) here.\n",
    )?;
    let text = &found[0].text;
    assert_eq!(text.as_str(), "A bold link here.");
    let at = text.as_str().find("bold link").ok_or("no phrase")?;
    assert_eq!(text.file_offset(at), Some(4));
    Ok(())
}

#[test]
fn a_code_span_reads_as_one_word() -> TestResult {
    let found = blocks(&["text"], "a.md", "Then run `cargo test` now.\n")?;
    let text = &found[0].text;
    assert_eq!(text.as_str(), "Then run x now.");
    assert!(text.overlaps_code(&(5..10)));
    assert!(!text.overlaps_code(&(0..4)));
    Ok(())
}

#[test]
fn a_word_count_with_a_code_span() -> TestResult {
    let found = blocks(
        &["sentence"],
        "a.md",
        "One two `alpha beta gamma delta` five.\n",
    )?;
    assert_eq!(texts(&found), ["One two x five."]);
    assert_eq!(words(found[0].text.as_str()).len(), 4);
    Ok(())
}

#[test]
fn a_word_count_with_a_link() -> TestResult {
    let found = blocks(
        &["sentence"],
        "a.md",
        "One two [three](https://example.com/a/b/c) four five.\n",
    )?;
    assert_eq!(texts(&found), ["One two three four five."]);
    assert_eq!(words(found[0].text.as_str()).len(), 5);
    Ok(())
}

#[test]
fn a_list_of_scopes() -> TestResult {
    let source = indoc! {"
        # A marker heading

        | marker |
        |:--|
        | cell |

        A marker.
    "};
    let found = blocks(&["heading", "table.header"], "a.md", source)?;
    assert_eq!(texts(&found), ["A marker heading", "marker"]);
    Ok(())
}

#[test]
fn an_exclusion_leaves_out_blocks_of_that_scope() -> TestResult {
    let found = blocks(
        &["sentence & ~blockquote"],
        "a.md",
        indoc! {"
            A marker here.

            > - A marker in a list.
        "},
    )?;
    assert_eq!(texts(&found), ["A marker here."]);
    let found = blocks(
        &["sentence & ~blockquote"],
        "a.md",
        indoc! {"
            A marker here.

            > Quote text.
            >
            > - A marker in a list.
        "},
    )?;
    assert_eq!(texts(&found), ["A marker here.", "A marker in a list."]);
    Ok(())
}

#[test]
fn a_block_comment_and_a_doc_comment() -> TestResult {
    let found = blocks(&["text.comment.block"], "a.rs", "/* A marker here. */\n")?;
    assert_eq!(texts(&found), ["A marker here."]);
    let found = blocks(
        &["text.comment.doc"],
        "a.rs",
        indoc! {"
            // A marker here.
            /// A marker there.
        "},
    )?;
    assert_eq!(texts(&found), ["A marker there."]);
    Ok(())
}

#[test]
fn a_url_in_a_comment_is_a_link() -> TestResult {
    let source = fs::read_to_string(fixture::path("tests/fixtures/url-comments.rs"))?;
    let found = blocks(&["link"], "a.rs", &source)?;
    assert_eq!(texts(&found), ["https://bare.example"]);
    Ok(())
}

#[test]
fn a_string_literal_is_never_prose() -> TestResult {
    let found = blocks(
        &["raw"],
        "a.rs",
        indoc! {r#"
            let s = "basically fine";
            // basically fine
        "#},
    )?;
    assert_eq!(texts(&found), ["// basically fine"]);
    Ok(())
}

#[test]
fn an_unknown_scope_is_refused() {
    let error = Selector::parse(&["chapter".to_owned()]).err();
    assert!(error.is_some_and(|error| error.to_string().contains("chapter")));
}

#[test]
fn words_follow_the_prose_pattern() {
    let counted = |text: &str| -> Vec<String> {
        words(text)
            .into_iter()
            .map(|range| text[range].to_owned())
            .collect()
    };
    assert_eq!(
        counted("Don't stop the U.S. team."),
        ["Don't", "stop", "the", "U.S.", "team"]
    );
    assert_eq!(counted("Ab, 12 c."), ["Ab", "12", "c"]);
    assert_eq!(counted("naïve café"), ["naïve", "café"]);
    assert_eq!(counted("U.S.A"), ["U.S.", "A"]);
    assert_eq!(counted("-- ;;"), Vec::<String>::new());
}

#[test]
fn a_combining_mark_ends_a_word() {
    // U+0345 has the Alphabetic property but is a mark and no letter, so
    // prose's `\p{L}` stops at it.
    let text = "a\u{0345}b";
    let found: Vec<&str> = words(text).into_iter().map(|range| &text[range]).collect();
    assert_eq!(found, ["a", "b"]);
}

#[test]
fn a_pipe_in_a_link_destination_outside_a_table_reads_as_nothing() -> TestResult {
    let found = blocks(
        &["paragraph"],
        "a.md",
        "Open [the page](https://x.example/a|b) now.\n",
    )?;
    assert_eq!(texts(&found), ["Open the page now."]);
    Ok(())
}

#[test]
fn a_negated_part_for_another_language() -> TestResult {
    let source = indoc! {"
        # Head

        Body.
    "};
    let found = blocks(&["text & ~heading.rs"], "a.md", source)?;
    assert_eq!(texts(&found), ["Head", "Body."]);
    let found = blocks(&["text & ~heading.md"], "a.md", source)?;
    assert_eq!(texts(&found), ["Body."]);
    Ok(())
}

#[test]
fn an_item_that_names_only_another_language() -> TestResult {
    let source = indoc! {"
        # Head

        Body.
    "};
    let found = blocks(&["~heading.rs"], "a.md", source)?;
    assert_eq!(texts(&found), Vec::<&str>::new());
    let found = blocks(&["~heading.md"], "a.md", source)?;
    assert_eq!(texts(&found), ["Body."]);
    Ok(())
}

#[test]
fn an_exclusion_belongs_to_its_item() -> TestResult {
    let source = indoc! {"
        # See [the guide](u.md) now

        See [the guide](u.md) now.
    "};
    let found = blocks(&["heading", "paragraph & ~link"], "a.md", source)?;
    assert_eq!(texts(&found), ["See the guide now", "See           now."]);
    Ok(())
}

#[test]
fn a_later_paragraph_of_an_item_is_a_paragraph() -> TestResult {
    let source = indoc! {"
        - First.

          A marker here.
    "};
    let found = blocks(&["list"], "a.md", source)?;
    assert_eq!(texts(&found), ["First."]);
    let found = blocks(&["paragraph"], "a.md", source)?;
    assert_eq!(texts(&found), ["A marker here."]);
    Ok(())
}

#[test]
fn a_heading_inside_a_quote_is_a_heading() -> TestResult {
    let source = indoc! {"
        > A quote.
        >
        > # A heading
    "};
    let found = blocks(&["blockquote"], "a.md", source)?;
    assert_eq!(texts(&found), ["A quote."]);
    let found = blocks(&["heading"], "a.md", source)?;
    assert_eq!(texts(&found), ["A heading"]);
    Ok(())
}

#[test]
fn a_quote_that_opens_an_item_is_the_item() -> TestResult {
    let source = indoc! {"
        - > Opens the item.

        - First.

          > Second quote.
    "};
    let found = blocks(&["list"], "a.md", source)?;
    assert_eq!(texts(&found), ["Opens the item.", "First."]);
    let found = blocks(&["blockquote"], "a.md", source)?;
    assert_eq!(texts(&found), ["Second quote."]);
    Ok(())
}

#[test]
fn a_dotted_sentence_is_a_sentence_in_the_scope() -> TestResult {
    let source = indoc! {"
        A paragraph.

        - An item.
    "};
    let found = blocks(&["sentence.list"], "a.md", source)?;
    assert_eq!(texts(&found), ["An item."]);
    Ok(())
}

#[test]
fn table_selects_cells_and_not_rows() -> TestResult {
    let source = indoc! {"
        | H1 | H2 |
        |:--|:--|
        | B1 | B2 |
    "};
    let found = blocks(&["table"], "a.md", source)?;
    assert_eq!(texts(&found), ["H1", "H2", "B1", "B2"]);
    let found = blocks(&["table.row"], "a.md", source)?;
    assert_eq!(found.len(), 2);
    Ok(())
}

#[test]
fn a_paragraph_after_a_fenced_block_in_an_item_is_a_paragraph() -> TestResult {
    let source = indoc! {"
        - ```text
          code
          ```

          After the fence.
    "};
    let found = blocks(&["paragraph"], "a.md", source)?;
    assert_eq!(texts(&found), ["After the fence."]);
    let found = blocks(&["list"], "a.md", source)?;
    assert_eq!(texts(&found), Vec::<&str>::new());
    Ok(())
}

#[test]
fn a_paragraph_after_a_fenced_block_in_a_quote_is_a_paragraph() -> TestResult {
    let source = indoc! {"
        > ```text
        > code
        > ```
        >
        > After the fence.
    "};
    let found = blocks(&["paragraph"], "a.md", source)?;
    assert_eq!(texts(&found), ["After the fence."]);
    let found = blocks(&["blockquote"], "a.md", source)?;
    assert_eq!(texts(&found), Vec::<&str>::new());
    Ok(())
}

#[test]
fn a_quote_in_a_list_item_gives_its_first_paragraph_to_the_item() -> TestResult {
    let source = indoc! {"
        - > Para one.
          >
          > Para two.
    "};
    let found = blocks(&["list"], "a.md", source)?;
    assert_eq!(texts(&found), ["Para one."]);
    let found = blocks(&["paragraph"], "a.md", source)?;
    assert_eq!(texts(&found), ["Para two."]);
    let found = blocks(&["blockquote"], "a.md", source)?;
    assert_eq!(texts(&found), Vec::<&str>::new());
    Ok(())
}

#[test]
fn a_front_matter_part_ends_in_the_extension_of_a_language() -> TestResult {
    let source = indoc! {"
        ---
        title: A very good start.
        ---

        Body.
    "};
    let markdown = blocks(&["frontmatter.title.md"], "a.md", source)?;
    let mdx = blocks(&["frontmatter.title.md"], "a.mdx", source)?;
    let named = blocks(&["frontmatter.title.markdown"], "a.md", source)?;
    assert_eq!(named.len(), 1, "a name of Markdown ends the part too");
    assert_eq!(markdown.len(), 1, "the title of the Markdown file");
    assert_eq!(mdx.len(), 0, "no block of an MDX file");
    Ok(())
}

#[test]
fn a_front_matter_part_that_names_markdown_limits_every_value() -> TestResult {
    let source = indoc! {"
        ---
        title: A start.
        summary: An end.
        ---

        Body.
    "};
    let markdown = blocks(&["frontmatter.md"], "a.md", source)?;
    let mdx = blocks(&["frontmatter.md"], "a.mdx", source)?;
    assert_eq!(markdown.len(), 2, "every value of the Markdown file");
    assert_eq!(mdx.len(), 0, "no value of an MDX file");
    Ok(())
}

#[test]
fn a_front_matter_key_that_is_an_extension_stays_a_key() -> TestResult {
    let source = indoc! {"
        ---
        toc: A very good start.
        ---

        Body.
    "};
    let found = blocks(&["frontmatter.toc"], "a.md", source)?;
    assert_eq!(found.len(), 1, "the value of the key toc");
    Ok(())
}

/// The alt text of an inline `img` tag is an `alt` block of its own, as Vale
/// 66bbb85 reads it.
/// No `link` block and no sentence contains it, and the paragraph reads around
/// it.
#[rstest]
#[case::first(0, "badge", 0, 45)]
#[case::second(1, "logo", 2, 31)]
#[case::third(2, "badge", 4, 27)]
fn the_alt_text_of_an_inline_img_is_an_alt_block(
    #[case] index: usize,
    #[case] word: &str,
    #[case] line: usize,
    #[case] column: usize,
) -> TestResult {
    let source = concat_lines(&[
        r#"Build <a href="u"><img src="b.svg" alt="the badge"></a> now."#,
        "",
        r#"See <img src="l.png" alt="our logo"> here."#,
        "",
        r#"[link <img src="x" alt="a badge"> here](u) end."#,
    ]);
    let alts = blocks(&["alt"], "a.md", &source)?;
    assert_eq!(texts(&alts), ["the badge", "our logo", "a badge"]);
    // Vale's columns for the last word of each, counted from 1.
    let block = &alts[index];
    let at = block.text.as_str().find(word).ok_or("no word")?;
    let range = block
        .text
        .file_range(at..at + word.len())
        .ok_or("no range")?;
    let line_start = source
        .split_inclusive('\n')
        .take(line)
        .map(str::len)
        .sum::<usize>();
    assert_eq!(range.start - line_start + 1, column, "{word}");
    let links = blocks(&["link"], "a.md", &source)?;
    let link_leaks: Vec<&str> = texts(&links)
        .into_iter()
        .filter(|text| text.contains("badge"))
        .collect();
    assert_eq!(link_leaks, Vec::<&str>::new());
    let sentences = blocks(&["sentence"], "a.md", &source)?;
    let sentence_leaks: Vec<&str> = texts(&sentences)
        .into_iter()
        .filter(|text| text.contains("badge") || text.contains("logo"))
        .collect();
    assert_eq!(sentence_leaks, Vec::<&str>::new());
    Ok(())
}
