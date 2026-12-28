//! A rule's `scope`: which nodes of the tree a rule reads.
//!
//! A scope is a list of items, and a node is read when any item selects it.
//! An item is parts joined by `&`, and every part must match.
//!
//! A part is a dotted scope name.
//! A `~` before it leaves out an element.
//! Its last piece can be a language, by any name, alias or extension in
//! langdex. The language limits the part to nodes in that language.

use std::{error::Error, fmt};

use crate::{language::Language as Reader, tree::Scope as NodeScope};

/// A language a scope part names.
type Language = &'static langdex::Language;

/// An inline element whose text a scope reads as spaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Inline {
    Link,
    Strong,
    Emphasis,
    Code,
}

impl Inline {
    /// The inline element a `~` part of this name blanks instead of leaving
    /// out.
    fn of(name: &str) -> Option<Self> {
        match name {
            "link" => Some(Self::Link),
            "strong" => Some(Self::Strong),
            "emphasis" => Some(Self::Emphasis),
            "code" => Some(Self::Code),
            _ => None,
        }
    }

    pub(crate) const fn scope(self) -> NodeScope {
        match self {
            Self::Link => NodeScope::Link,
            Self::Strong => NodeScope::Strong,
            Self::Emphasis => NodeScope::Emphasis,
            Self::Code => NodeScope::Code,
        }
    }
}

/// Why a scope item was refused.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScopeError {
    /// The item as written.
    pub scope: String,
    /// What is wrong with it.
    pub message: String,
}

impl fmt::Display for ScopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` {}", self.scope, self.message)
    }
}

impl Error for ScopeError {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Part {
    /// The dotted scope name, without its language.
    name: String,
    negated: bool,
    language: Option<Language>,
}

impl Part {
    /// Whether the part matches a node with `languages`: it has no language, or
    /// one of the node's.
    fn applies_to(&self, languages: &[Language]) -> bool {
        self.language
            .is_none_or(|wanted| languages.contains(&wanted))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Alternative {
    parts: Vec<Part>,
}

/// A parsed `scope`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selector {
    alternatives: Vec<Alternative>,
    declared: bool,
}

/// Whether the dotted scope `name` is `part`, or inside it.
///
/// `text` alone is the prose leaves.
/// It does not reach the scopes below it, which are the comments.
fn named(part: &str, name: &str) -> bool {
    match part {
        "text" => name == "text",
        // Vale's `table` is the cells, and has no scope for a row.
        "table" if name == "table.row" => false,
        _ => name
            .strip_prefix(part)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.')),
    }
}

/// Whether a scope part is positive or negated with `~`.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Polarity {
    Positive,
    Negative,
}

/// Whether a selection query matches a whole block or a sentence inside it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unit {
    Block,
    Sentence,
}

/// The scope names a part of `written` holds, or `None` when it is no scope
/// hakkiri defines.
///
/// Vale reads `sentence.list` as `sentence & list`.
fn scope_names(written: &str, polarity: Polarity) -> Option<Vec<&str>> {
    let names = match written.strip_prefix("sentence.") {
        Some(rest) if polarity == Polarity::Positive => vec!["sentence", rest],
        _ => vec![written],
    };
    names.iter().all(|name| is_scope(name)).then_some(names)
}

/// Whether `name` is a scope hakkiri defines.
fn is_scope(name: &str) -> bool {
    // A key of the front matter completes `frontmatter` and
    // `text.frontmatter`, so any name below them is one.
    let front = |prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('.'))
    };
    matches!(name, "text" | "sentence" | "text.frontmatter")
        || front("frontmatter")
        || front("text.frontmatter")
        || NodeScope::ALL.iter().any(|scope| named(name, scope.name()))
}

/// Splits one trimmed scope part into its scope names and optional trailing
/// language.
fn parse_part(written: &str, polarity: Polarity) -> Option<(Vec<&str>, Option<Language>)> {
    let front = written.starts_with("frontmatter.") || written.starts_with("text.frontmatter.");
    let front_lang = front
        .then(|| {
            let (rest, piece) = written.rsplit_once('.')?;
            let named_parts = scope_names(rest, polarity)?;
            let language = langdex::by_extension(piece).or_else(|| langdex::by_name(piece))?;
            matches!(Reader::of(language), Some(Reader::Markdown | Reader::Mdx))
                .then_some((named_parts, Some(language)))
        })
        .flatten();
    front_lang
        .or_else(|| scope_names(written, polarity).map(|parts| (parts, None)))
        .or_else(|| {
            let (rest, piece) = written.rsplit_once('.')?;
            let named_parts = scope_names(rest, polarity)?;
            let language = langdex::by_name(piece)?;
            Some((named_parts, Some(language)))
        })
}

impl Selector {
    /// Parses the items of a rule's `scope`. No item reads as `text`.
    ///
    /// # Errors
    ///
    /// Returns a [`ScopeError`] for an item that names no scope.
    pub fn parse(items: &[String]) -> Result<Self, ScopeError> {
        let declared = !items.is_empty();
        let text = [String::from("text")];
        let items = if declared { items } else { &text };
        let mut alternatives = Vec::new();
        for item in items {
            let refuse = |message: &str| ScopeError {
                scope: item.clone(),
                message: message.to_owned(),
            };
            let mut parts = Vec::new();
            for written in item.split('&') {
                let written = written.trim();
                let (polarity, written) = written
                    .strip_prefix('~')
                    .map_or((Polarity::Positive, written), |rest| {
                        (Polarity::Negative, rest.trim())
                    });
                // A key of the front matter may be any name.
                // So a front matter part ends in a language when its last piece
                // is Markdown or Markdown with embedded components (MDX).
                // Those are the languages that have front matter.
                //
                // Any other part ends in a language only when the whole part is
                // not a scope, and the rest of it is one.
                let (named_parts, language) = parse_part(written, polarity)
                    .ok_or_else(|| refuse("is not a scope hakkiri defines"))?;
                let last = named_parts.len();
                for (index, name) in named_parts.into_iter().enumerate() {
                    parts.push(Part {
                        name: name.to_owned(),
                        negated: polarity == Polarity::Negative,
                        language: language.filter(|_| index + 1 == last),
                    });
                }
            }
            alternatives.push(Alternative { parts });
        }
        Ok(Self {
            alternatives,
            declared,
        })
    }

    /// Whether the rule wrote a `scope`.
    #[must_use]
    pub const fn is_declared(&self) -> bool {
        self.declared
    }

    /// Whether the scope is none, or `text` alone: a `metric` rule then
    /// measures the prose of the whole file instead of the blocks it selects.
    pub(crate) fn measures_file(&self) -> bool {
        match self.alternatives.as_slice() {
            [item] => matches!(
                item.parts.as_slice(),
                [part] if part.name == "text" && !part.negated && part.language.is_none()
            ),
            _ => false,
        }
    }

    /// Whether any item selects sentences.
    pub(crate) fn wants_sentences(&self) -> bool {
        self.alternatives.iter().any(Alternative::wants_sentences)
    }

    /// What a block reads, or `None` when no item selects it.
    ///
    /// `names` are the scope names the block has, and `languages` are the
    /// languages it is in.
    /// `around` are the names of the element around the block that a part may
    /// use beside the block's own, as `link` does in `title & link`.
    ///
    /// An item still needs a part that matches the block itself.
    /// The block reads as spaces the inline elements that the selecting items
    /// leave out, such as `~link`.
    /// An item that does not select the block leaves out nothing.
    pub(crate) fn reads(
        &self,
        names: &[&str],
        around: &[&str],
        languages: &[Language],
        unit: Unit,
    ) -> Option<Vec<Inline>> {
        let mut blank = Vec::new();
        let mut selected = false;
        for item in &self.alternatives {
            if item.selects(names, around, languages, unit) {
                selected = true;
                for inline in item.blank(languages) {
                    if !blank.contains(&inline) {
                        blank.push(inline);
                    }
                }
            }
        }
        selected.then_some(blank)
    }
}

impl Alternative {
    /// The inline elements the item leaves out in a node with `languages`.
    fn blank(&self, languages: &[Language]) -> impl Iterator<Item = Inline> {
        self.parts
            .iter()
            .filter(move |part| part.negated && part.applies_to(languages))
            .filter_map(|part| Inline::of(&part.name))
    }

    fn wants_sentences(&self) -> bool {
        self.parts
            .iter()
            .any(|part| !part.negated && part.name == "sentence")
    }

    fn matches_positive(
        &self,
        names: &[&str],
        around: &[&str],
        languages: &[Language],
        unit: Unit,
    ) -> bool {
        let mut has_positive = false;
        let mut names_the_block = false;
        for part in self.parts.iter().filter(|part| !part.negated) {
            has_positive = true;
            if !part.applies_to(languages) {
                return false;
            }
            match (
                part.name == "sentence",
                names.iter().any(|name| named(&part.name, name)),
                around.iter().any(|name| named(&part.name, name)),
            ) {
                (true, _, _) if unit == Unit::Sentence => names_the_block = true,
                (true, _, _) | (false, false, false) => return false,
                (false, true, _) => names_the_block = true,
                (false, false, true) => {}
            }
        }
        if has_positive { names_the_block } else { names.contains(&"text") }
    }

    fn selects(&self, names: &[&str], around: &[&str], languages: &[Language], unit: Unit) -> bool {
        // A sentence is read for an item that names sentences, and only that
        // one: an item such as `heading` reads the whole heading.
        // An item whose every part names another language selects nothing,
        // whether its parts are negated or not.
        let unit_ok = unit != Unit::Sentence || self.wants_sentences();
        let any_language = self.parts.iter().any(|part| part.applies_to(languages));
        // A negated part that names the element around the block leaves the
        // block out, so `title & ~link` selects no title of a link.
        // The names of inline elements are read as blank in a block that has
        // them, and only the element around a block excludes it here.
        let excluded_by_around = self.parts.iter().any(|part| {
            part.negated
                && part.applies_to(languages)
                && around.iter().any(|name| named(&part.name, name))
        });
        unit_ok
            && any_language
            && self.matches_positive(names, around, languages, unit)
            && !excluded_by_around
            && self
                .parts
                .iter()
                .filter(|part| {
                    part.negated && Inline::of(&part.name).is_none() && part.applies_to(languages)
                })
                .all(|part| !names.iter().any(|name| named(&part.name, name)))
    }
}
