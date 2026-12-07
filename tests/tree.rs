//! Snapshot and span tests for the document tree.
//!
//! Each snapshot lists the nodes of one fixture, one per line: the scope, the
//! byte span, and the text the span covers. The span tests assert the byte
//! spans that the document-tree spec states.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test loads its fixture with `?` and fails through an assertion."
)]

#[path = "tree/parsing.rs"]
mod parsing;
#[path = "tree/structure.rs"]
mod structure;

#[path = "common/fixture.rs"]
mod fixture;

use std::error::Error;
use std::fs;
use std::path::Path;

use ctl_core::indoc;
use hakkiri::{Error as ParseError, Language, Node, Scope, Tree, parse};

type TestResult = Result<(), Box<dyn Error>>;

struct Fixture {
    source: String,
    tree: Tree,
}

/// Reads `tests/fixtures/<name>`.
///
/// The suffix keeps the Markdown and prose linters from reading the fixture,
/// and `name` keeps the extension that picks its language.
fn load(name: &str) -> Result<Fixture, Box<dyn Error>> {
    let path = fixture::path("tests/fixtures").join(name);
    let source = fs::read_to_string(path)?;
    let language =
        Language::from_path(Path::new(name)).ok_or("a fixture with an unknown extension")?;
    let tree = parse(language, &source)?;
    Ok(Fixture { source, tree })
}

impl Fixture {
    /// Every node, parents before children, indented by depth.
    fn render(&self) -> String {
        let mut lines = Vec::new();
        for root in &self.tree.roots {
            self.render_node(root, 0, &mut lines);
        }
        lines.join("\n")
    }

    fn render_node(&self, node: &Node, depth: usize, lines: &mut Vec<String>) {
        let segments: Vec<String> = node
            .segments
            .iter()
            .map(|segment| format!("{}..{}", segment.start, segment.end))
            .collect();
        lines.push(format!(
            "{}{} {}..{} [{}] {:?}",
            "  ".repeat(depth),
            node.scope,
            node.span.start,
            node.span.end,
            segments.join(", "),
            self.text(node),
        ));
        for child in &node.children {
            self.render_node(child, depth + 1, lines);
        }
    }

    /// The text of `node`: its segments joined by a line feed.
    fn text(&self, node: &Node) -> String {
        node.text(&self.source)
            .unwrap_or_else(|| "<segment outside the file>".to_owned())
    }

    /// Every node of `scope`, parents before children.
    fn nodes(&self, scope: Scope) -> Vec<&Node> {
        fn collect<'a>(node: &'a Node, scope: Scope, found: &mut Vec<&'a Node>) {
            if node.scope == scope {
                found.push(node);
            }
            for child in &node.children {
                collect(child, scope, found);
            }
        }
        let mut found = Vec::new();
        for root in &self.tree.roots {
            collect(root, scope, &mut found);
        }
        found
    }

    /// The text of every node below `raw` and its comment node: the Markdown
    /// nodes.
    fn prose(&self) -> Vec<String> {
        fn collect(fixture: &Fixture, node: &Node, found: &mut Vec<String>) {
            let wrapper = matches!(
                node.scope,
                Scope::Raw
                    | Scope::CommentLine
                    | Scope::CommentBlock
                    | Scope::CommentDocLine
                    | Scope::CommentDocBlock
            );
            if !wrapper {
                found.push(fixture.text(node));
            }
            for child in &node.children {
                collect(fixture, child, found);
            }
        }
        let mut found = Vec::new();
        for root in &self.tree.roots {
            collect(self, root, &mut found);
        }
        found
    }

    fn texts(&self, scope: Scope) -> Vec<String> {
        self.nodes(scope)
            .into_iter()
            .map(|node| self.text(node))
            .collect()
    }
}

macro_rules! snapshots {
    ($($test:ident: $fixture:literal,)*) => {
        $(
            #[test]
            fn $test() -> TestResult {
                insta::assert_snapshot!(load($fixture)?.render());
                Ok(())
            }
        )*
    };
}

snapshots! {
    snapshot_heading_paragraph: "heading-paragraph.md",
    snapshot_headings: "headings.md",
    snapshot_heading_syntax: "heading-syntax.md",
    snapshot_nested_list: "nested-list.md",
    snapshot_table: "table.md",
    snapshot_code_and_markup: "code-and-markup.md",
    snapshot_inline: "inline.md",
    snapshot_mdx: "mdx.mdx",
    snapshot_block_comment: "block-comment.rs",
    snapshot_block_comments: "block-comments.rs",
    snapshot_string_url: "string-url.rs",
    snapshot_doc_lines: "doc-lines.rs",
    snapshot_doc_link_indented: "doc-link-indented.rs",
    snapshot_bare_url: "bare-url.rs",
    snapshot_jsdoc: "jsdoc.ts",
    snapshot_jsdoc_tags: "jsdoc-tags.js",
    snapshot_jsdoc_braces: "jsdoc-braces.ts",
    snapshot_line_comments: "line-comments.rs",
    snapshot_cuts_md: "cuts.md",
    snapshot_cuts_rs: "cuts.rs",
    snapshot_esm: "esm.mdx",
    snapshot_esm_literals: "esm-literals.mdx",
    snapshot_table_no_pipes: "table-no-pipes.md",
    snapshot_jsdoc_more: "jsdoc-more.ts",
    snapshot_banner: "banner.rs",
    snapshot_crlf_md: "crlf.md",
    snapshot_html_block: "html-block.md",
    snapshot_html_block_crlf: "html-block-crlf.md",
    snapshot_quote_paragraph: "quote-paragraph.md",
    snapshot_crlf_rs: "crlf.rs",
    snapshot_tabs_rs: "tabs.rs",
    snapshot_tabs_md: "tabs.md",
    snapshot_unicode: "unicode.rs",
    snapshot_no_stars: "no-stars.ts",
    snapshot_jsx_text: "jsx-text.tsx",
    snapshot_unterminated: "unterminated.js",
    snapshot_doc_indented_lines: "doc-indented-lines.rs",
    snapshot_tsx: "view.tsx",
    snapshot_mjs: "module.mjs",
}

/// The number of levels in the deepest branch of `tree`, counted without
/// recursion.
fn depth(tree: &Tree) -> usize {
    let mut deepest = 0;
    let mut pending: Vec<(&Node, usize)> = tree.roots.iter().map(|root| (root, 1)).collect();
    while let Some((node, level)) = pending.pop() {
        deepest = deepest.max(level);
        pending.extend(node.children.iter().map(|child| (child, level + 1)));
    }
    deepest
}

#[test]
fn a_syntax_error_in_an_export_block_fails_the_file() -> TestResult {
    let result = parse(
        Language::Mdx,
        indoc! {"
            Intro.

            export const = 1

            Prose after.
        "},
    );
    let Err(ParseError::Mdx(message)) = result else {
        return Err(format!("expected an MDX error, got {result:?}").into());
    };
    insta::assert_snapshot!(message.to_string(), @"3:8: Unexpected syntax in an import or export (hakkiri:esm)");
    Ok(())
}

/// The text of each paragraph in `source`, with whether it is first in its
/// container.
fn firsts(source: &str) -> Result<Vec<(String, bool)>, Box<dyn Error>> {
    let tree = parse(Language::Markdown, source)?;
    let mut found = Vec::new();
    let mut pending: Vec<&Node> = tree.roots.iter().rev().collect();
    while let Some(node) = pending.pop() {
        if node.scope == Scope::Paragraph {
            let text = node.text(source).ok_or("a segment outside the source")?;
            found.push((text, node.first));
        }
        pending.extend(node.children.iter().rev());
    }
    Ok(found)
}

const FIRST_CASES: [(&str, &[(&str, bool)]); 21] = [
    (
        indoc! {"
            - One.

              Two.
        "},
        &[("One.", true), ("Two.", false)],
    ),
    (
        indoc! {"
            - ```
              x
              ```

              Two.
        "},
        &[("Two.", false)],
    ),
    (
        indoc! {"
            > * * *
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
            > -
            >
            > Two.
        "},
        &[("Two.", false)],
    ),
    (
        indoc! {"
            > [r]: /u
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
            > <!-- c -->
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
                > <div>x</div>
                >
                > Two.
            "},
        &[("x", true), ("Two.", false)],
    ),
    (
        indoc! {"
            > <hr>
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
            > <div>
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
                > <!-- c --> <div>x</div>
                >
                > Two.
            "},
        &[("x", true), ("Two.", false)],
    ),
    (
        indoc! {"
            > <span>
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
            > <hr>
            > <hr>
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
            > </div>
            >
            > Two.
        "},
        &[("Two.", false)],
    ),
    (
        indoc! {"
            > <?x y ?>
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
                > <?php echo \"<div>\"; ?>
                >
                > Two.
            "},
        &[("\"; ?>", true), ("Two.", false)],
    ),
    (
        indoc! {"
                > <![CDATA[<div>]]>
                >
                > Two.
            "},
        &[("]]>", true), ("Two.", false)],
    ),
    (
        indoc! {"
            > <!DOCTYPE html><div>
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
            > <div title=\"a>b\">
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
            > <hr title=\"a><div>\">
            >
            > Two.
        "},
        &[("Two.", true)],
    ),
    (
        indoc! {"
                > One
                lazy
                >
                > Two.
            "},
        &[
            (
                indoc! {"
                One
                lazy"},
                true,
            ),
            ("Two.", false),
        ],
    ),
    (
        indoc! {"
                - > One.
                  >
                  > Two.
            "},
        &[("One.", true), ("Two.", false)],
    ),
];

/// The language of each node of the fixture, in order.
/// A node with no language of its own gives `None`.
fn languages(node: &Node, found: &mut Vec<(Scope, Option<&'static str>)>) {
    found.push((node.scope, node.language.map(|language| language.name)));
    for child in &node.children {
        languages(child, found);
    }
}

#[test]
fn strong_text_and_a_link() -> TestResult {
    let fixture = load("markup.md")?;
    let paragraphs = fixture.texts(Scope::Paragraph);
    assert_eq!(paragraphs[0], "A bold link here.");
    assert_eq!(fixture.texts(Scope::Strong), ["bold"]);
    assert_eq!(fixture.texts(Scope::Link)[0], "link");
    Ok(())
}

#[test]
fn a_code_span_and_an_image() -> TestResult {
    let fixture = load("markup.md")?;
    assert_eq!(fixture.texts(Scope::Code), ["cargo test"]);
    assert_eq!(fixture.texts(Scope::Alt), ["the logo"]);
    assert_eq!(fixture.texts(Scope::Paragraph)[1], "Run cargo test near .");
    Ok(())
}

#[test]
fn an_autolink_is_a_gap_around_itself() -> TestResult {
    let fixture = load("markup.md")?;
    assert_eq!(fixture.texts(Scope::Paragraph)[2], "Read  first.");
    assert_eq!(fixture.texts(Scope::Link)[1], "https://b.example");
    Ok(())
}

#[test]
fn a_tag_whose_closing_tag_is_past_its_element_opens_none() -> TestResult {
    // `</i>` lies past the `<b>` element that contains `<i>`, so `<i>` is a tag
    // and no element.
    // The text after `</b>` stays in the paragraph once.
    let fixture = load("crossed-tags.md")?;
    assert_eq!(fixture.nodes(Scope::Strong).len(), 1);
    assert_eq!(fixture.nodes(Scope::Emphasis).len(), 0);
    let paragraph = fixture.texts(Scope::Paragraph).join("");
    assert_eq!(paragraph.matches("end.").count(), 1);
    assert_eq!(paragraph.matches(" y").count(), 1);
    Ok(())
}

#[test]
fn an_email_or_a_www_address_stays_in_the_text_around_it() -> TestResult {
    let fixture = load("addresses.md")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        ["Mail me@b.example, me@b.example or www.b.example now."]
    );
    assert_eq!(
        fixture.texts(Scope::Link),
        ["me@b.example", "me@b.example", "www.b.example"]
    );
    Ok(())
}

#[test]
fn markdown_reads_as_vales_converter_reads_it() -> TestResult {
    let fixture = load("markdown-readings.md")?;
    assert_eq!(
        fixture.texts(Scope::Paragraph),
        [
            "Get . now.",
            "A well-known word.",
            indoc! {"
                First
                second."},
            "A claim stands.",
            "The source.",
            "Use this and that now.",
            "See  now.",
        ]
    );
    assert_eq!(fixture.texts(Scope::TableCell), ["a", "b"]);
    assert_eq!(fixture.texts(Scope::List), ["The source."]);
    assert_eq!(fixture.texts(Scope::Strong), ["this"]);
    assert_eq!(fixture.texts(Scope::Link), ["that", "https://a.example"]);
    Ok(())
}

#[test]
fn a_pipe_in_a_link_destination_outside_a_table_is_no_space() -> TestResult {
    let fixture = load("pipe-link.md")?;
    assert_eq!(fixture.texts(Scope::Paragraph), ["Open the page now."]);
    Ok(())
}

#[test]
fn a_bare_url_in_a_comment_is_a_gap_around_itself() -> TestResult {
    let fixture = load("bare-url-gap.rs")?;
    assert_eq!(
        fixture.texts(Scope::CommentLine),
        [fixture.source.trim_end()]
    );
    assert_eq!(fixture.texts(Scope::Paragraph), ["Read  first."]);
    assert_eq!(fixture.texts(Scope::Link), ["https://bare.example"]);
    Ok(())
}

#[test]
fn two_fences_and_an_indented_block() -> TestResult {
    assert_eq!(load("code-blocks.md")?.tree.code_blocks, 3);
    Ok(())
}

#[test]
fn a_source_file_has_no_code_blocks() -> TestResult {
    assert_eq!(load("doc-lines.rs")?.tree.code_blocks, 0);
    Ok(())
}

#[test]
fn a_paragraph_in_a_markdown_file() -> TestResult {
    let fixture = load("heading-paragraph.md")?;
    let heading = fixture.nodes(Scope::Heading1);
    let paragraph = fixture.nodes(Scope::Paragraph);
    assert_eq!(heading.len(), 1);
    assert_eq!(heading[0].span, 2..7);
    assert_eq!(paragraph.len(), 1);
    assert_eq!(paragraph[0].span, 9..18);
    Ok(())
}
