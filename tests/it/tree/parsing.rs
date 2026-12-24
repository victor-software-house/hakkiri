//! Split integration tests for `tree`.

use rstest::rstest;

use super::*;

#[test]
fn a_nested_list() -> TestResult {
    let fixture = load("nested-list.md")?;
    let lists = fixture.nodes(Scope::List);
    let one = lists.first().ok_or("no list node")?;
    assert!(fixture.text(one).starts_with("One"));
    let two = one
        .children
        .iter()
        .find(|child| child.scope == Scope::List)
        .ok_or("no nested list node")?;
    assert!(fixture.text(two).starts_with("Two"));
    Ok(())
}

#[test]
fn a_table() -> TestResult {
    let fixture = load("table.md")?;
    let rows = fixture.nodes(Scope::TableRow);
    assert_eq!(rows.len(), 3);
    // A row reads its cells without the pipes, one space apart.
    assert_eq!(
        fixture.texts(Scope::TableRow),
        ["Name Note", "a b", "longer cell code and strong"]
    );
    let headers = fixture.texts(Scope::TableHeader);
    assert_eq!(headers, ["Name", "Note"]);
    let cells = fixture.texts(Scope::TableCell);
    assert_eq!(cells, ["a", "b", "longer cell", "code and strong"]);
    for row in &rows[..2] {
        assert!(row.children.iter().all(|cell| cell.scope != Scope::Raw));
    }
    assert_eq!(rows[0].children.len(), 2);
    assert!(
        rows[0]
            .children
            .iter()
            .all(|cell| cell.scope == Scope::TableHeader)
    );
    assert_eq!(rows[1].children.len(), 2);
    assert!(
        rows[1]
            .children
            .iter()
            .all(|cell| cell.scope == Scope::TableCell)
    );
    Ok(())
}

#[rstest]
#[case::example("https://example.com")]
#[case::definition("https://definition.example")]
fn a_url_in_a_fenced_block(#[case] url: &str) -> TestResult {
    let fixture = load("code-and-markup.md")?;
    assert!(
        !fixture.prose().iter().any(|text| text.contains(url)),
        "{url} reached a prose node"
    );
    Ok(())
}

#[test]
fn a_fenced_block_keeps_its_url_in_raw_scope() -> TestResult {
    let fixture = load("code-and-markup.md")?;
    let raw = fixture.nodes(Scope::Raw);
    assert_eq!(raw.len(), 1);
    assert_eq!(raw[0].span, 0..fixture.source.len());
    assert!(fixture.text(raw[0]).contains("https://example.com"));
    Ok(())
}

#[test]
fn a_front_matter_value_is_a_node_of_its_own() -> TestResult {
    let fixture = load("code-and-markup.md")?;
    let values = fixture.nodes(Scope::FrontMatter);
    assert_eq!(values.len(), 1);
    assert_eq!(fixture.text(values[0]), "A title");
    assert_eq!(values[0].label.as_deref(), Some("title"));
    Ok(())
}

#[test]
fn text_in_an_html_block_is_prose() -> TestResult {
    let fixture = load("code-and-markup.md")?;
    assert!(
        fixture
            .prose()
            .iter()
            .any(|text| text == "https://html.example")
    );
    assert!(!fixture.prose().iter().any(|text| text.contains("<div")));
    Ok(())
}

#[test]
fn spans_are_bytes_not_characters() -> TestResult {
    let fixture = load("inline.md")?;
    assert_eq!(
        fixture.texts(Scope::Link),
        ["link", "a reference", "https://bare.example", "naïve link",]
    );
    assert_eq!(fixture.texts(Scope::Code), ["code"]);
    assert_eq!(fixture.texts(Scope::Strong), ["strong"]);
    assert_eq!(fixture.texts(Scope::Emphasis), ["emphasis"]);
    assert_eq!(fixture.texts(Scope::Alt), ["alt *text*", "logo"]);
    Ok(())
}

#[rstest]
fn a_jsx_element_with_text(
    #[values(
        "import",
        "export",
        r#"title="t""#,
        "<Note",
        "</Note>",
        "<b>",
        "<Callout>"
    )]
    markup: &str,
) -> TestResult {
    let fixture = load("mdx.mdx")?;
    let paragraphs = fixture.texts(Scope::Paragraph);
    assert!(paragraphs.iter().any(|text| text == "Read this."));
    for text in fixture.prose() {
        assert!(
            !text.contains(markup),
            "{markup} reached the prose node {text:?}"
        );
    }
    assert!(paragraphs.iter().any(|text| text == "A paragraph inside."));
    // Vale reads an expression as code, in a heading and in a line of text.
    assert_eq!(fixture.texts(Scope::Code), ["{meta.title}", "{expression}"]);
    assert_eq!(fixture.texts(Scope::List), ["A list item"]);
    // One paragraph, with the expression and the tags as gaps in its segments.
    assert_eq!(
        paragraphs
            .iter()
            .filter(|text| text.starts_with("Text with"))
            .collect::<Vec<_>>(),
        ["Text with  inside and bold too."]
    );
    Ok(())
}

#[test]
fn a_rust_block_comment() -> TestResult {
    let fixture = load("block-comment.rs")?;
    let comments = fixture.nodes(Scope::CommentBlock);
    assert_eq!(comments.len(), 1);
    let paragraph = comments[0].children.first().ok_or("no paragraph")?;
    assert_eq!(paragraph.scope, Scope::Paragraph);
    assert_eq!(paragraph.span, 3..10);
    assert_eq!(fixture.text(paragraph), "A note.");
    Ok(())
}

#[test]
fn a_string_that_holds_a_url() -> TestResult {
    let fixture = load("string-url.rs")?;
    assert_eq!(fixture.texts(Scope::CommentLine), ["// see the docs"]);
    assert_eq!(fixture.texts(Scope::Paragraph), ["see the docs"]);
    assert_eq!(fixture.tree.roots.len(), 1);
    assert_eq!(fixture.texts(Scope::Raw), ["// see the docs"]);
    Ok(())
}

#[test]
fn a_doc_comment_over_three_lines() -> TestResult {
    let fixture = load("doc-lines.rs")?;
    let comments = fixture.nodes(Scope::CommentDocLine);
    // The `///` group, and the `//!` line.
    assert_eq!(comments.len(), 2);
    assert!(
        comments[0]
            .children
            .iter()
            .all(|child| child.scope == Scope::Paragraph)
    );
    let paragraphs: Vec<_> = comments[0]
        .children
        .iter()
        .map(|child| fixture.text(child))
        .collect();
    assert_eq!(paragraphs, ["First line", "Second paragraph."]);
    let plain = fixture.nodes(Scope::CommentLine);
    assert_eq!(plain.len(), 2);
    assert_eq!(
        fixture.text(plain[0]),
        indoc! {"
            // A plain comment
            // over two lines."}
    );
    Ok(())
}

#[test]
fn a_link_in_an_indented_doc_comment() -> TestResult {
    let fixture = load("doc-link-indented.rs")?;
    let links = fixture.nodes(Scope::Link);
    assert_eq!(links.len(), 1);
    let doc_line = "    /// See [the guide](https://g.example).";
    let line_start = fixture
        .source
        .find(doc_line)
        .ok_or("fixture line not found")?;
    let text = "the guide";
    let start = line_start + doc_line.find(text).ok_or("link not in line")?;
    assert_eq!(links[0].span, start..start + text.len());
    Ok(())
}

#[test]
fn a_bare_url_in_a_plain_comment_is_a_link() -> TestResult {
    let fixture = load("bare-url.rs")?;
    assert_eq!(fixture.texts(Scope::Link), ["https://bare.example"]);
    assert_eq!(fixture.texts(Scope::Code), ["https://span.example"]);
    Ok(())
}

#[test]
fn a_parameter_tag() -> TestResult {
    let fixture = load("jsdoc.ts")?;
    let paragraphs = fixture.texts(Scope::Paragraph);
    assert_eq!(
        paragraphs,
        [
            "Sum two numbers.",
            "The first number.",
            "The second number.",
            "The sum, as a number.",
            "add them",
        ]
    );
    for text in fixture.prose() {
        assert!(!text.contains("@param"), "{text:?}");
    }
    Ok(())
}

#[test]
fn braces_in_a_parameter_tag() -> TestResult {
    let fixture = load("jsdoc-braces.ts")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        [
            "A stray brace in the name.",
            "See {@link Other} for the description.",
            "A nested type."
        ]
    );
    Ok(())
}

#[test]
fn a_paragraph_over_two_line_comments() -> TestResult {
    let fixture = load("line-comments.rs")?;
    let paragraphs = fixture.nodes(Scope::Paragraph);
    assert_eq!(paragraphs.len(), 1);
    // `// Read the guide` starts at byte 0 and `// before you start.` at 18.
    assert_eq!(paragraphs[0].segments, [3..17, 21..38]);
    assert_eq!(paragraphs[0].span, 3..38);
    assert_eq!(
        fixture.text(paragraphs[0]),
        indoc! {"
            Read the guide
            before you start."}
    );
    Ok(())
}

#[test]
fn a_paragraph_over_indented_doc_lines() -> TestResult {
    let fixture = load("doc-indented-lines.rs")?;
    let paragraphs = fixture.nodes(Scope::Paragraph);
    assert_eq!(paragraphs.len(), 1);
    assert_eq!(paragraphs[0].segments.len(), 2);
    assert_eq!(
        fixture.text(paragraphs[0]),
        indoc! {"
            First line of the summary,
            second line."}
    );
    for segment in &paragraphs[0].segments {
        let line_start = fixture.source[..segment.start]
            .rfind('\n')
            .map_or(0, |i| i + 1);
        assert_eq!(&fixture.source[line_start..segment.start], "    /// ");
    }
    Ok(())
}

#[rstest]
#[case::example("https://example.com")]
#[case::def("https://def.example")]
#[case::html("https://h.example")]
#[case::inline("https://x.example")]
fn code_html_and_definitions_are_gaps(#[case] url: &str) -> TestResult {
    let fixture = load("cuts.md")?;
    assert!(
        !fixture.prose().iter().any(|text| text.contains(url)),
        "{url} reached a prose node"
    );
    assert_eq!(fixture.texts(Scope::Paragraph), ["An item", "Click here."]);
    assert_eq!(fixture.texts(Scope::List), ["An item"]);
    Ok(())
}

#[test]
fn html_in_a_doc_comment_is_a_gap() -> TestResult {
    let fixture = load("cuts.rs")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        ["Use Vec here, and Vec<u8> there."]
    );
    Ok(())
}

#[test]
fn an_export_block_with_a_blank_line() -> TestResult {
    let fixture = load("esm.mdx")?;
    assert_eq!(fixture.texts(Scope::Paragraph), ["Text."]);
    assert_eq!(fixture.texts(Scope::Heading1), ["Heading"]);
    assert!(
        !fixture
            .prose()
            .iter()
            .any(|text| text.contains("esm.example"))
    );
    Ok(())
}

#[test]
fn table_rows_without_outer_pipes_and_in_a_quote() -> TestResult {
    let fixture = load("table-no-pipes.md")?;
    assert_eq!(
        fixture.texts(Scope::TableRow),
        ["Name Note", "a b", "Q R", "c d"]
    );
    assert_eq!(
        fixture.texts(Scope::TableHeader),
        ["Name", "Note", "Q", "R"]
    );
    assert_eq!(fixture.texts(Scope::TableCell), ["a", "b", "c", "d"]);
    Ok(())
}

#[rstest]
fn jsdoc_types_names_and_examples_are_not_prose(
    #[values("const x", "@Component", "class A", "{number}", "{string}")] code: &str,
) -> TestResult {
    let fixture = load("jsdoc-more.ts")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        [
            "Summary line.",
            "The count.",
            "The name.",
            "The type.",
            "Called when finished.",
            indoc! {"
                {@link Other} for more.
                Text with a fence:"},
        ]
    );
    let prose = fixture.prose().join("\n");
    assert!(!prose.contains(code), "{code} reached the prose");
    Ok(())
}

#[test]
fn a_banner_leaves_no_punctuation() -> TestResult {
    let fixture = load("banner.rs")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        [
            indoc! {"
            Banner
            x"},
            "Banner block",
            "Text."
        ]
    );
    Ok(())
}

#[rstest]
#[case::crlf_rs("crlf.rs")]
#[case::tabs_rs("tabs.rs")]
#[case::tabs_md("tabs.md")]
fn line_endings_and_tabs_stay_out_of_the_text(#[case] name: &str) -> TestResult {
    let fixture = load(name)?;
    let paragraphs = fixture.texts(Scope::Paragraph);
    assert!(!paragraphs.is_empty(), "{name} gave no paragraph");
    let bad: Vec<&str> = paragraphs
        .iter()
        .map(String::as_str)
        .filter(|text| text.contains('\r') || text.contains("///"))
        .collect();
    assert_eq!(bad, Vec::<&str>::new(), "{name}");
    Ok(())
}

#[test]
fn crlf_paragraphs_strip_carriage_returns() -> TestResult {
    assert_eq!(
        load("crlf.md")?.texts(Scope::Paragraph),
        [
            indoc! {"
            First line
            second line."},
            "item"
        ]
    );
    assert_eq!(
        load("crlf.rs")?.texts(Scope::Paragraph),
        [
            indoc! {"
            First line
            second line."},
            indoc! {"
            Block
            text."}
        ]
    );
    assert_eq!(
        load("tabs.rs")?.texts(Scope::Paragraph),
        [
            indoc! {"
                Tabbed line one
                tabbed line two"},
            indoc! {"
                Starred with tabs.
                Second."}
        ]
    );
    Ok(())
}

#[test]
fn non_ascii_text_in_a_comment() -> TestResult {
    let fixture = load("unicode.rs")?;
    assert_eq!(fixture.texts(Scope::Link), ["lien", "lien"]);
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        ["Café naïve lien — ünï", "Ünï lien", "Ünïcode block"]
    );
    Ok(())
}

#[test]
fn a_doc_block_without_stars() -> TestResult {
    let fixture = load("no-stars.ts")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        [indoc! {"
            Plain text line one.
            Line two."}]
    );
    Ok(())
}

#[test]
fn slashes_in_jsx_text_are_not_a_comment() -> TestResult {
    let fixture = load("jsx-text.tsx")?;
    assert_eq!(fixture.texts(Scope::CommentLine), ["// real comment"]);
    assert_eq!(fixture.texts(Scope::Raw), ["// real comment"]);
    Ok(())
}

/// The tree builder keeps its own stack.
/// A document nests as deep as markdown-rs reads it: 1,000 levels of block
/// quotes or lists.
#[test]
fn deeply_nested_quotes_and_lists() -> TestResult {
    let quotes = format!("{} deep\n", ">".repeat(1000));
    let tree = parse(Language::Markdown, &quotes)?;
    assert_eq!(tree.roots.len(), 1);
    assert!(depth(&tree) > 1000);
    let mut lists = String::new();
    for level in 0..1000 {
        lists.push_str(&"  ".repeat(level));
        lists.push_str("- item\n");
    }
    let tree = parse(Language::Markdown, &lists)?;
    assert_eq!(tree.roots.len(), 1);
    assert!(depth(&tree) > 1000);
    Ok(())
}

#[test]
fn literals_in_an_export_block() -> TestResult {
    let fixture = load("esm-literals.mdx")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        [
            "Prose after a template.",
            "Prose after a template with a blank line.",
            "Prose after a regular expression.",
            "Prose after a regular expression with a quote.",
            "Prose after an apostrophe.",
            "Prose after a keyword and a regular expression.",
            "Prose after typeof and a quote in a regular expression.",
            "Prose after a character class.",
            "Prose after an escaped slash.",
            "Prose after a backtick in JSX text.",
            "Prose after a closing tag in parentheses.",
            "Prose after a template with a blank line in JSX.",
            "Prose after an apostrophe in a function.",
            "Prose after an object split by a blank line.",
            "Prose after an argument list split by a blank line.",
            "Prose after a JSX element split by a blank line.",
        ]
    );
    Ok(())
}

#[test]
fn an_unclosed_export_block_fails_the_file() {
    let result = parse(
        Language::Mdx,
        indoc! {"
        export const a = {

        Prose.
    "},
    );
    assert!(matches!(result, Err(ParseError::Mdx(_))), "{result:?}");
}

#[test]
fn a_missing_bracket_at_the_end_reads_on() -> TestResult {
    let fixture = {
        let source = indoc! {"
            export const a = f(1

            )

            Prose.
        "}
        .to_owned();
        let tree = parse(Language::Mdx, &source)?;
        Fixture { source, tree }
    };
    assert_eq!(fixture.texts(Scope::Paragraph), ["Prose."]);
    Ok(())
}

#[test]
fn a_quote_with_only_a_definition_has_no_node() -> TestResult {
    let tree = parse(Language::Markdown, "> [a]: https://a.example\n")?;
    assert!(tree.roots.iter().all(|root| root.children.is_empty()));
    Ok(())
}

#[test]
fn a_paragraph_in_a_quote_or_a_list_item_leaves_out_the_markers() -> TestResult {
    let fixture = load("quote-paragraph.md")?;
    let paragraphs = fixture.nodes(Scope::Paragraph);
    let texts: Vec<String> = paragraphs
        .iter()
        .map(|paragraph| fixture.text(paragraph))
        .collect();
    assert_eq!(
        texts,
        [
            indoc! {"
                First line
                second line."},
            indoc! {"
                Nested one
                nested two."},
            indoc! {"
                Item first
                item second"},
            indoc! {"
                Child first
                child second"},
            indoc! {"
                Quoted item
                continues here."},
            indoc! {"
                Lazy start
                lazy line."},
        ]
    );
    for paragraph in paragraphs {
        assert_eq!(paragraph.segments.len(), 2);
        for segment in &paragraph.segments {
            let line = fixture.source.get(segment.clone()).unwrap_or_default();
            assert_eq!(line, line.trim(), "{line:?} keeps a marker or indentation");
            assert!(!line.starts_with('>'), "{line:?} keeps a marker");
        }
    }
    Ok(())
}

#[test]
fn a_heading_leaves_out_its_hashes_and_underline() -> TestResult {
    let fixture = load("heading-syntax.md")?;
    assert_eq!(
        fixture.texts(Scope::Heading1),
        [
            "Closed",
            indoc! {"
            Multi line
            setext"},
            "Quoted heading"
        ]
    );
    assert_eq!(
        fixture.texts(Scope::Heading2),
        ["Closed with more", "Setext two"]
    );
    assert_eq!(fixture.texts(Scope::Heading3), ["Hash# stays"]);
    assert_eq!(fixture.texts(Scope::Heading4), Vec::<String>::new());
    Ok(())
}
