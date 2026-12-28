//! The text of an HTML block of a Markdown file, as nodes of the tree.
//!
//! [`crate::html`] reads the block as Vale does and gives the runs of text.
//! Each run is a byte range in the text of the block.
//! The text of the block omits the quote and list item markers that surround
//! it in the file.
//! So this module maps each range back to the file, one line at a time.

use std::ops::Range;

use crate::{
    html::{self, Block, Inline, Place},
    tree::{Join, Node, Reading, Scope},
};

/// Whether a block or node is the first child inside its enclosing item or
/// container.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Slot {
    First,
    Later,
}

/// One line of the block, and where it lies in the file.
#[derive(Debug)]
struct Line {
    /// The bytes of the line, as a range of the block text, without its `\r`.
    block: Range<usize>,
    /// The file byte of `block.start`.
    source: usize,
}

/// The lines of an HTML block, mapped to the file.
#[derive(Debug)]
struct Lines {
    lines: Vec<Line>,
}

impl Lines {
    /// Matches the lines of `html`, the text of the block, to the lines of
    /// `span` in `source`.
    ///
    /// A line of the file contains the block's line, after the markers of the
    /// quotes and list items around it.
    /// Returns `None` when a line of the file does not end with the block's.
    fn new(source: &str, span: &Range<usize>, html: &str) -> Option<Self> {
        let slice = source.get(span.clone())?;
        let mut source_lines = slice.split('\n');
        let mut lines = Vec::new();
        let mut value_at = 0;
        let mut source_at = span.start;
        for line in html.split('\n') {
            let in_file = source_lines.next()?;
            let kept = line.trim_end_matches('\r');
            let in_file_kept = in_file.trim_end_matches('\r');
            if !in_file_kept.ends_with(kept) {
                return None;
            }
            lines.push(Line {
                block: value_at..value_at + kept.len(),
                source: source_at + (in_file_kept.len() - kept.len()),
            });
            value_at += line.len() + 1;
            source_at += in_file.len() + 1;
        }
        Some(Self { lines })
    }

    /// The byte of the file at the byte `at` of the block.
    fn offset(&self, at: usize) -> usize {
        self.lines
            .iter()
            .rev()
            .find(|line| line.block.start <= at)
            .or_else(|| self.lines.first())
            .map_or(0, |line| {
                line.source + at.clamp(line.block.start, line.block.end) - line.block.start
            })
    }

    /// The ranges of the file that contain the bytes `range` of the block, one
    /// for each line.
    fn map(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        self.lines
            .iter()
            .filter_map(|line| {
                let start = range.start.max(line.block.start);
                let end = range.end.min(line.block.end);
                (start < end).then(|| {
                    let offset = line.source - line.block.start;
                    start + offset..end + offset
                })
            })
            .collect()
    }
}

const fn inline_scope(kind: Inline) -> Scope {
    match kind {
        Inline::Link => Scope::Link,
        Inline::Strong => Scope::Strong,
        Inline::Emphasis => Scope::Emphasis,
        Inline::Code => Scope::Code,
    }
}

/// The segments of some pieces of a block, and how each reads.
struct Run {
    segments: Vec<Range<usize>>,
    reads: Vec<Reading>,
}

impl Lines {
    /// The segments of the pieces `pieces` of `block`, a segment for each line
    /// of each piece.
    fn run(&self, block: &Block, pieces: Range<usize>) -> Run {
        let mut run = Run {
            segments: Vec::new(),
            reads: Vec::new(),
        };
        for piece in block.pieces.get(pieces).unwrap_or_default() {
            for (line, range) in self.map(&piece.range).into_iter().enumerate() {
                run.segments.push(range);
                run.reads.push(Reading {
                    before: if line == 0 { piece.reading.before } else { Join::Gap },
                    ..piece.reading
                });
            }
        }
        run
    }

    /// The node for one block of text, or `None` when it contains no text, or
    /// hakkiri has no scope for it.
    fn block(&self, block: &Block, slot: Slot, then: usize) -> Option<Node> {
        let whole = self.run(block, 0..block.pieces.len());
        let mut children: Vec<Node> = block
            .captures
            .iter()
            .filter_map(|capture| {
                let inside = self.run(block, capture.pieces.clone());
                Node::from_segments(inline_scope(capture.inline), inside.segments, Vec::new())
                    .map(|node| node.with_reads(inside.reads))
            })
            .collect();
        children.sort_by_key(|child| child.span.start);
        let leaf = |scope, children: Vec<Node>| {
            Node::from_segments(scope, whole.segments.clone(), children)
                .map(|node| node.with_reads(whole.reads.clone()))
        };
        let node = match block.place {
            Place::Paragraph => leaf(Scope::Paragraph, children),
            Place::Heading(depth) => leaf(Scope::heading(depth)?, children),
            Place::Header => leaf(Scope::TableHeader, children),
            Place::Cell => leaf(Scope::TableCell, children),
            Place::TableCaption => leaf(Scope::TableCaption, children),
            Place::FigureCaption => leaf(Scope::FigureCaption, children),
            Place::Meta => leaf(Scope::Meta, Vec::new()),
            Place::List | Place::Blockquote => {
                let inner = Node {
                    first: true,
                    ..leaf(Scope::Paragraph, children)?
                };
                let container =
                    if block.place == Place::List { Scope::List } else { Scope::Blockquote };
                Node::from_segments(container, whole.segments.clone(), vec![inner])
                    .map(|node| node.with_reads(whole.reads.clone()))
            }
        };
        let closes = block.flushed_at.map_or(then, |at| self.offset(at));
        node.map(|mut node| {
            node.first = slot == Slot::First;
            close_at(&mut node, closes);
            node
        })
    }
}

/// Makes `node` and the nodes inside it close at the byte `at`.
/// Vale reads the text of a block, and the elements inside it, when a tag
/// flushes it.
fn close_at(node: &mut Node, at: usize) {
    node.closes = at;
    for child in &mut node.children {
        close_at(child, at);
    }
}

/// The byte of the file where the first token of the HTML block `html` flushes
/// the text before it.
/// The block is the part of `source` that `span` covers.
/// It is `None` when no token does.
pub(crate) fn flushes_at(source: &str, span: &Range<usize>, html: &str) -> Option<usize> {
    let at = html::flushes_at(html)?;
    Some(Lines::new(source, span, html).map_or(span.start, |lines| lines.offset(at)))
}

/// The nodes for the text of the HTML block `html`, which `span` covers in
/// `source`, or `None` when the lines of the block cannot be matched to the
/// file.
///
/// `slot` is [`Slot::First`] when the block starts the enclosing item or quote.
/// Its first text then gets that item or quote's scope.
/// `then` is the byte of the file where the tag after the block flushes the
/// text that no tag inside it does.
pub(crate) fn nodes(
    source: &str,
    span: &Range<usize>,
    html: &str,
    slot: Slot,
    then: usize,
) -> Option<Vec<Node>> {
    let walk = html::walk(html);
    if walk.blocks.is_empty()
        && walk.alts.is_empty()
        && walk.descriptions.is_empty()
        && walk.titles.is_empty()
    {
        return Some(Vec::new());
    }
    let lines = Lines::new(source, span, html)?;
    let mut nodes = Vec::new();
    for (index, block) in walk.blocks.iter().enumerate() {
        let block_slot = if slot == Slot::First && index == 0 { Slot::First } else { Slot::Later };
        nodes.extend(lines.block(block, block_slot, then));
    }
    for (scope, ranges) in [
        (Scope::Alt, &walk.alts),
        (Scope::Description, &walk.descriptions),
    ] {
        for range in ranges {
            nodes.extend(Node::from_segments(scope, lines.map(range), Vec::new()));
        }
    }
    nodes.extend(title_nodes(&lines, &walk.titles));
    nodes.sort_by_key(|node| node.span.start);
    Some(nodes)
}

/// The nodes for the `title` attributes of the tags `titles` lists.
///
/// A title of an `a` or an `img` tag sits in an empty node of the element.
/// So `title & link` and `title & image` select it as they select the title of
/// a Markdown link and image.
fn title_nodes(lines: &Lines, titles: &[(Range<usize>, Option<Scope>)]) -> Vec<Node> {
    titles
        .iter()
        .filter_map(|(range, holder)| {
            let title = Node::from_segments(Scope::Title, lines.map(range), Vec::new())?;
            Some(match holder {
                Some(element) => {
                    let at = title.span.start;
                    Node::new(*element, at..at, vec![title])
                }
                None => title,
            })
        })
        .collect()
}

/// The nodes for the `title` attributes of the tag text `tag`.
/// The tag is the opening tag of an inline HTML element, or of a JavaScript
/// XML (JSX) element.
/// It is in `source`, where `span` covers it.
///
/// Vale reads such an attribute only through `raw`. The `title` scope reads it
/// too, so a rule on `title` sees what a rule on `raw` sees in a title.
pub(crate) fn tag_titles(source: &str, span: &Range<usize>, tag: &str) -> Vec<Node> {
    let walk = html::walk(tag);
    if walk.titles.is_empty() {
        return Vec::new();
    }
    Lines::new(source, span, tag).map_or_else(Vec::new, |lines| title_nodes(&lines, &walk.titles))
}

/// The nodes for an inline HTML tag `tag` in a line of text, which `span`
/// covers in `source`.
/// They are its `title` attributes, as [`tag_titles`] gives them, and the alt
/// text of an `img` tag.
///
/// The alt text is an `alt` node of its own, as Vale reads it.
/// So the paragraph reads around it, and a rule on `link` does not select it.
pub(crate) fn inline_tag_nodes(source: &str, span: &Range<usize>, tag: &str) -> Vec<Node> {
    let walk = html::walk(tag);
    if walk.titles.is_empty() && walk.alts.is_empty() {
        return Vec::new();
    }
    let Some(lines) = Lines::new(source, span, tag) else {
        return Vec::new();
    };
    let mut nodes: Vec<Node> = walk
        .alts
        .iter()
        .filter_map(|range| Node::from_segments(Scope::Alt, lines.map(range), Vec::new()))
        .collect();
    nodes.extend(title_nodes(&lines, &walk.titles));
    nodes.sort_by_key(|node| node.span.start);
    nodes
}
