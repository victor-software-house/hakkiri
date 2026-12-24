//! Selection: the scope-selection scenarios of the rule-engine change, and the
//! scope scenarios of the rule-files spec.
//!
//! Each test selects the blocks a scope reads in one input, and checks their
//! text and where it lies in the file.

mod scopes;

use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use ctl_core::indoc;
use hakkiri::scope::Selector;
use hakkiri::select::{Block, select};
use hakkiri::words::words;
use hakkiri::{Language, Scope, parse};
use rstest::rstest;

use crate::common::fixture;

type TestResult = Result<(), Box<dyn Error>>;

/// The blocks that `scope` reads in `source`, a file named `file`.
fn blocks(scope: &[&str], file: &str, source: &str) -> Result<Vec<Block>, Box<dyn Error>> {
    let path = Path::new(file);
    let language = Language::from_path(path).ok_or("a file with an unknown extension")?;
    let tree = parse(language, source)?;
    let items: Vec<String> = scope.iter().map(|item| (*item).to_owned()).collect();
    let own = langdex::by_path(file);
    Ok(select(
        &Selector::parse(&items)?,
        &tree,
        source,
        own.as_slice(),
    )?)
}

/// The lines joined with a line feed after each.
fn concat_lines(lines: &[&str]) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

fn texts(blocks: &[Block]) -> Vec<&str> {
    blocks.iter().map(|block| block.text.as_str()).collect()
}

/// A link, an image and a definition, each with a title that contains `marker`.
fn titled() -> String {
    concat_lines(&[
        r#"A [link](u.html "a link marker") and ![img](i.png 'an image marker') end."#,
        "",
        "[ref]: u.html (a definition marker)",
        "",
    ])
}

#[test]
fn heading_selects_every_level() -> TestResult {
    let found = blocks(
        &["heading"],
        "a.md",
        indoc! {"
        # A marker

        ### Another marker
    "},
    )?;
    assert_eq!(texts(&found), ["A marker", "Another marker"]);
    assert_eq!(found[0].scope, Scope::Heading1);
    assert_eq!(found[1].scope, Scope::Heading3);
    Ok(())
}

#[test]
fn text_comment_selects_every_comment() -> TestResult {
    let found = blocks(
        &["text.comment"],
        "a.rs",
        indoc! {"
            // A marker.

            /// Another marker.
        "},
    )?;
    assert_eq!(texts(&found), ["A marker.", "Another marker."]);
    assert_eq!(found[0].scope, Scope::CommentLine);
    assert_eq!(found[1].scope, Scope::CommentDocLine);
    Ok(())
}

#[test]
fn a_comment_reads_without_its_markers() -> TestResult {
    let source = indoc! {"
        fn f() {}
            /// A marker.
    "};
    let found = blocks(&["text.comment"], "a.rs", source)?;
    let block = &found[0];
    let at = block.text.as_str().find("marker").ok_or("no marker")?;
    let range = block
        .text
        .file_range(at..at + "marker".len())
        .ok_or("no range")?;
    assert_eq!(&source[range.clone()], "marker");
    let line_start = source[..range.start].rfind('\n').map_or(0, |at| at + 1);
    // Columns 11 to 16 of the line, counted from 1.
    assert_eq!(range.start - line_start + 1, 11);
    Ok(())
}

#[test]
fn text_selects_the_prose_leaves() -> TestResult {
    let found = blocks(
        &["text"],
        "a.md",
        indoc! {"
        # A marker

        A marker.

        - A marker
    "},
    )?;
    assert_eq!(texts(&found), ["A marker", "A marker.", "A marker"]);
    Ok(())
}

#[test]
fn title_selects_the_title_of_a_link_an_image_and_a_definition() -> TestResult {
    let source = concat_lines(&[
        r#"A [link](u.html "a marker") and ![img](i.png 'an marker') end."#,
        "",
        "[ref]: u.html (a third marker)",
        "",
    ]);
    let found = blocks(&["title"], "a.md", &source)?;
    assert_eq!(texts(&found), ["a marker", "an marker", "a third marker"]);
    assert!(found.iter().all(|block| block.scope == Scope::Title));
    Ok(())
}

#[test]
fn a_title_of_a_long_run_of_backslashes_costs_its_length() -> TestResult {
    let run = "\\\\".repeat(100_000);
    let source = format!("[a](u.html \"{run}\")\n");
    let started = Instant::now();
    let found = blocks(&["title"], "a.md", &source)?;
    assert_eq!(texts(&found), [run.as_str()]);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    Ok(())
}

/// HTML blocks with `<a>`, `<img>`, and `<div>` titles containing `marker`.
fn html_titled() -> String {
    concat_lines(&[
        r#"<p>See <a href="u.html" title="an a marker">the link</a>.</p>"#,
        "",
        r#"<img src="i.png" alt="an alt" title="an img marker">"#,
        "",
        r#"<div title="a div marker">Some text.</div>"#,
        "",
    ])
}

#[test]
fn title_and_link_select_only_the_title_of_a_link() -> TestResult {
    let source = titled();
    let found = |scope: &str| -> Result<Vec<String>, Box<dyn Error>> {
        Ok(texts(&blocks(&[scope], "a.md", &source)?)
            .into_iter()
            .map(str::to_owned)
            .collect())
    };
    assert_eq!(found("title & link")?, ["a link marker"]);
    assert_eq!(found("title & image")?, ["an image marker"]);
    assert_eq!(
        found("title")?,
        ["a link marker", "an image marker", "a definition marker"]
    );
    Ok(())
}

#[rstest]
#[case::link("link")]
#[case::image("image")]
fn markdown_title_does_not_leak_into_enclosing_scope(#[case] scope: &str) -> TestResult {
    let source = titled();
    let selected = blocks(&[scope], "a.md", &source)?;
    let found = texts(&selected);
    assert!(
        found.iter().all(|text| !text.contains("marker")),
        "{scope} leaked title text: {found:?}"
    );
    Ok(())
}

#[test]
fn a_negated_element_leaves_out_the_titles_it_holds() -> TestResult {
    let source = titled();
    let found = |scope: &str| -> Result<Vec<String>, Box<dyn Error>> {
        Ok(texts(&blocks(&[scope], "a.md", &source)?)
            .into_iter()
            .map(str::to_owned)
            .collect())
    };
    assert_eq!(
        found("title & ~link")?,
        ["an image marker", "a definition marker"]
    );
    assert_eq!(
        found("title & ~image")?,
        ["a link marker", "a definition marker"]
    );
    let html = concat_lines(&[
        r#"<p><a href="u" title="an a marker">x</a></p>"#,
        "",
        r#"<img src="i.png" title="an img marker">"#,
        "",
    ]);
    let html = html.as_str();
    let in_html = |scope: &str| -> Result<Vec<String>, Box<dyn Error>> {
        Ok(texts(&blocks(&[scope], "a.md", html)?)
            .into_iter()
            .map(str::to_owned)
            .collect())
    };
    assert_eq!(in_html("title & ~link")?, ["an img marker"]);
    assert_eq!(in_html("title & ~image")?, ["an a marker"]);
    Ok(())
}

#[test]
fn image_selects_the_alt_text_of_an_image() -> TestResult {
    let found = blocks(
        &["image"],
        "a.md",
        "A ![an alt marker](i.png \"t\") and ![](j.png \"u\").\n",
    )?;
    assert_eq!(texts(&found), ["an alt marker"]);
    let found = blocks(
        &["title & image"],
        "a.md",
        "A ![](j.png \"an empty marker\") end.\n",
    )?;
    assert_eq!(texts(&found), ["an empty marker"]);
    Ok(())
}

#[test]
fn a_title_in_a_heading_and_in_a_table_cell_is_a_link_title() -> TestResult {
    let source = concat_lines(&[
        r#"# A [heading](u.html "a heading marker")"#,
        "",
        "| Cell |",
        "|:--|",
        r#"| [cell](u.html "a cell marker") |"#,
        "",
    ]);
    let found = blocks(&["title & link"], "a.md", &source)?;
    assert_eq!(texts(&found), ["a heading marker", "a cell marker"]);
    Ok(())
}

#[test]
fn title_selects_the_title_attribute_of_an_html_block() -> TestResult {
    let source = "<p title=\"an html marker\">Some text.</p>\n";
    let found = blocks(&["title"], "a.md", source)?;
    assert_eq!(texts(&found), ["an html marker"]);
    let found = blocks(&["text"], "a.md", source)?;
    assert_eq!(texts(&found), ["Some text."]);
    Ok(())
}

#[test]
fn title_and_link_select_the_title_of_an_html_a_tag_and_title_and_image_that_of_an_img_tag()
-> TestResult {
    let source = html_titled();
    let found = |scope: &str| -> Result<Vec<String>, Box<dyn Error>> {
        Ok(texts(&blocks(&[scope], "a.md", &source)?)
            .into_iter()
            .map(str::to_owned)
            .collect())
    };
    assert_eq!(found("title & link")?, ["an a marker"]);
    assert_eq!(found("title & image")?, ["an img marker"]);
    assert_eq!(
        found("title")?,
        ["an a marker", "an img marker", "a div marker"]
    );
    Ok(())
}

#[rstest]
#[case::link("link")]
#[case::image("image")]
fn html_title_does_not_leak_into_enclosing_scope(#[case] scope: &str) -> TestResult {
    let source = html_titled();
    let selected = blocks(&[scope], "a.md", &source)?;
    let found = texts(&selected);
    assert!(
        found.iter().all(|text| !text.contains("marker")),
        "{scope} leaked title text: {found:?}"
    );
    Ok(())
}

#[test]
fn raw_still_reads_an_html_title_in_a_block_and_in_a_line() -> TestResult {
    let block = "<p title=\"an html marker\">Some text.</p>\n";
    let line = "A <span title=\"a line marker\">word</span> here.\n";
    let raw = |source: &str, marker: &str| -> Result<bool, Box<dyn Error>> {
        Ok(texts(&blocks(&["raw"], "a.md", source)?)
            .iter()
            .any(|text| text.contains(marker)))
    };
    assert!(raw(block, "an html marker")?);
    assert!(raw(line, "a line marker")?);
    // In a line of text, as in Vale, no prose scope reads the attribute.
    let text = blocks(&["text"], "a.md", line)?;
    assert!(texts(&text).iter().all(|text| !text.contains("marker")));
    Ok(())
}

#[test]
fn title_selects_the_title_attribute_of_inline_html_and_of_a_jsx_element() -> TestResult {
    let source = concat_lines(&[
        r#"A <a href="u" title="an a marker">x</a> and <span title="a span marker">y</span>"#,
        r#"and <img src="i.png" title="an img marker"> end."#,
        "",
        r#"# A heading <b title="a heading marker">x</b>"#,
        "",
        "| Cell |",
        "|:--|",
        r#"| <i title="a cell marker">x</i> |"#,
        "",
        r#"- An item <u title="an item marker">x</u>"#,
        "",
        r#"> A quote <a title="a quote marker""#,
        r#"> href="u">x</a> here."#,
        "",
    ]);
    let found = |scope: &str| -> Result<Vec<String>, Box<dyn Error>> {
        Ok(texts(&blocks(&[scope], "a.md", &source)?)
            .into_iter()
            .map(str::to_owned)
            .collect())
    };
    assert_eq!(
        found("title")?,
        [
            "an a marker",
            "a span marker",
            "an img marker",
            "a heading marker",
            "a cell marker",
            "an item marker",
            "a quote marker",
        ]
    );
    assert_eq!(found("title & link")?, ["an a marker", "a quote marker"]);
    assert_eq!(found("title & image")?, ["an img marker"]);
    assert!(found("text")?.iter().all(|text| !text.contains("marker")));
    let mdx = "A <Foo title=\"a jsx marker\" /> and <Bar title=\"a block marker\">text</Bar>.\n";
    let found = blocks(&["title"], "a.mdx", mdx)?;
    assert_eq!(texts(&found), ["a jsx marker", "a block marker"]);
    let rust = indoc! {r#"
        /// A <a title="a doc marker" href="u">x</a> here.
        fn f() {}
    "#};
    let found = blocks(&["title"], "a.rs", rust)?;
    assert_eq!(texts(&found), ["a doc marker"]);
    Ok(())
}

#[test]
fn the_title_of_a_tag_in_link_text_is_that_tags_and_not_the_links() -> TestResult {
    let source = concat_lines(&[
        r#"[A <span title="a nested marker">x</span> end](u "a link marker")"#,
        "",
        r#"[<img src="i.png" title="an inner img marker"> end](u)"#,
        "",
        r#"[A <i title="a reference marker">y</i>][r]"#,
        "",
        r#"[r]: u "a definition marker""#,
        "",
    ]);
    let found = |scope: &str| -> Result<Vec<String>, Box<dyn Error>> {
        let mut found: Vec<String> = texts(&blocks(&[scope], "a.md", &source)?)
            .into_iter()
            .map(str::to_owned)
            .collect();
        found.sort();
        Ok(found)
    };
    assert_eq!(
        found("title")?,
        [
            "a definition marker",
            "a link marker",
            "a nested marker",
            "a reference marker",
            "an inner img marker",
        ]
    );
    assert_eq!(found("title & link")?, ["a link marker"]);
    assert_eq!(found("title & image")?, ["an inner img marker"]);
    assert_eq!(
        found("title & ~link")?,
        [
            "a definition marker",
            "a nested marker",
            "a reference marker",
            "an inner img marker",
        ]
    );
    Ok(())
}

#[test]
fn no_prose_scope_reads_a_title() -> TestResult {
    let source = concat_lines(&[
        r#"A [link](u.html "a title marker") and ![img](i.png 'an image marker') end."#,
        "",
        "[ref]: u.html (a definition marker)",
        "",
    ]);
    let mut leaked = Vec::new();
    for scope in ["text", "paragraph", "link", "alt", "sentence"] {
        for block in blocks(&[scope], "a.md", &source)? {
            let text = block.text.as_str();
            if ["title marker", "image marker", "definition marker"]
                .into_iter()
                .any(|marker| text.contains(marker))
            {
                leaked.push((scope, text.to_owned()));
            }
        }
    }
    assert_eq!(leaked, Vec::<(&str, String)>::new());
    Ok(())
}

#[test]
fn a_link_without_a_title_and_an_escaped_quote_give_the_right_title() -> TestResult {
    let source = concat_lines(&[
        "A [plain](u.html) and [quoted](u.html \"say \\\"hi\\\" marker\") and [empty](u.html \"\") end.",
        "",
    ]);
    let found = blocks(&["title"], "a.md", &source)?;
    assert_eq!(texts(&found), ["say \\\"hi\\\" marker"]);
    Ok(())
}

#[test]
fn text_reaches_a_paragraph_in_a_comment() -> TestResult {
    let found = blocks(&["text"], "a.rs", "// A marker.\n")?;
    assert_eq!(texts(&found), ["A marker."]);
    assert_eq!(found[0].scope, Scope::Paragraph);
    Ok(())
}

#[test]
fn an_unset_scope_reads_as_text() -> TestResult {
    let found = blocks(
        &[],
        "a.md",
        indoc! {"
        | Name |
        |:--|
        | marker |
    "},
    )?;
    assert_eq!(texts(&found), ["Name", "marker"]);
    Ok(())
}

#[test]
fn paragraph_leaves_out_list_items_and_quotes() -> TestResult {
    let found = blocks(
        &["paragraph"],
        "a.md",
        indoc! {"
            - A marker item.

            A marker.

            > A quoted marker.
        "},
    )?;
    assert_eq!(texts(&found), ["A marker."]);
    Ok(())
}

#[test]
fn paragraph_skips_a_heading() -> TestResult {
    let source = indoc! {"
        # A marker

        Another marker.
    "};
    let found = blocks(&["paragraph"], "a.md", source)?;
    assert_eq!(texts(&found), ["Another marker."]);
    let start = found[0].text.file_offset(0).ok_or("no offset")?;
    assert_eq!(source[..start].matches('\n').count() + 1, 3);
    Ok(())
}

#[test]
fn sentence_selects_each_sentence() -> TestResult {
    let found = blocks(&["sentence"], "a.md", "One two. Three four five six.\n")?;
    assert_eq!(texts(&found), ["One two.", "Three four five six."]);
    assert!(found.iter().all(|block| block.sentence));
    Ok(())
}

#[test]
fn a_part_selects_the_sentences_inside_it() -> TestResult {
    let found = blocks(
        &["sentence & list"],
        "a.md",
        indoc! {"
        One two.

        - Three four.
    "},
    )?;
    assert_eq!(texts(&found), ["Three four."]);
    Ok(())
}

#[test]
fn a_heading_rule_reads_the_whole_heading() -> TestResult {
    let found = blocks(&["heading"], "a.md", "# One two. Three four.\n")?;
    assert_eq!(texts(&found), ["One two. Three four."]);
    Ok(())
}

#[test]
fn raw_rs_in_two_files() -> TestResult {
    assert_eq!(blocks(&["raw.rs"], "a.md", "A marker.\n")?, Vec::new());
    let found = blocks(&["raw.rs"], "a.rs", "// A marker.\n")?;
    assert_eq!(found.len(), 1);
    Ok(())
}

#[rstest]
#[case::js("a.js")]
#[case::jsx("a.jsx")]
#[case::mjs("a.mjs")]
#[case::cjs("a.cjs")]
fn one_language_several_extensions(#[case] file: &str) -> TestResult {
    let found = blocks(&["text.comment.js"], file, "// A marker.\n")?;
    assert_eq!(found.len(), 1, "{file}");
    Ok(())
}
