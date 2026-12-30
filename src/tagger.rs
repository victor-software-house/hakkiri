//! Part-of-speech tags for the words of one sentence.
//!
//! The tagger is an averaged perceptron over the Penn Treebank tags.
//! It is a port of the `tag` and `tokenize` packages of [prose] at `b33e60d`,
//! with the English model it ships.
//! [`Tagger::english()`] reads the model once per process.
//! [`Tagger::tag()`] tokenizes one sentence and tags each token.
//!
//! A few rules then correct the model's tags where it is wrong on the prose of
//! our documents.
//! They cover the possessive `'s`, a word in capitals, a modal in capitals, and
//! a semicolon.
//! They also cover a verb after a noun phrase, the verbs of saying and asking
//! after a noun, and the nouns of technical prose.
//!
//! [`Tagger::tag()`] and [`Tagger::tag_words()`] apply them.
//! [`Tagger::tag_code()`] reads a noun in place of each code span first.
//! [`Tagger::tag_treebank()`] does not, so a title is read as prose reads it.
//!
//! The model is trained on the Universal Dependencies English Web Treebank.
//! It is under the Creative Commons Attribution-ShareAlike 4.0 license.
//! Its notice is in `data/tagger/NOTICE.md`.
//!
//! [prose]: https://github.com/jdkato/prose/tree/b33e60dbff0492289b227f3681120ac057d8131b

mod corrections;
mod features;
mod model;
mod tokens;
mod treebank;

#[cfg(test)]
mod tests;

use std::{borrow::Cow, ops::Range, sync::LazyLock};

pub use model::FormatError;
use model::Model;
use regex::Regex;
use tokens::tokens;

use crate::assets::TAGGER_MODEL;

/// The word the model reads in place of a code span: a noun it tags `NN` in
/// every place a noun stands.
const CODE_NOUN: &str = "name";

/// The English tagger, read once per process.
static ENGLISH_TAGGER: LazyLock<Result<Tagger, FormatError>> =
    LazyLock::new(|| Tagger::from_bytes(TAGGER_MODEL));

/// Corpus marks for traces and elisions, such as `*-1` and `*T*-2`, which the
/// model never scores.
#[expect(
    clippy::expect_used,
    reason = "The pattern is a constant that compiles."
)]
static TRACE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:0|\*[0-9A-Za-z_?]\*|\*-[0-9]{1,3}|\*[A-Z]+\*-[0-9]{1,3}|\*)$")
        .expect("the trace pattern compiles")
});

/// Reusable per-sentence buffers for scoring words without per-word heap
/// allocations.
#[derive(Default)]
struct ScoreBuffers {
    /// Accumulated class scores for the current word.
    scores: Vec<f32>,
    /// Encoded feature key reused across all twenty features of each word.
    feature: Vec<u8>,
}

/// Whether `word` is a corpus bracket such as `-LRB-`, which is its own tag.
fn is_bracket(word: &str) -> bool {
    matches!(
        word.as_bytes(),
        [b'-', b'A'..=b'Z', b'A'..=b'Z', b'A'..=b'Z', b'-']
    )
}

/// A token of a sentence and its tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tagged<'a> {
    /// The byte range of the token in the sentence.
    pub range: Range<usize>,
    /// The Penn Treebank tag, such as `NN` or `MD`.
    pub tag: &'a str,
}

/// An averaged perceptron over the Penn Treebank tags.
#[derive(Debug)]
pub struct Tagger {
    model: Model,
}

impl Tagger {
    /// The English tagger that ships in the binary.
    ///
    /// The model is read once per process.
    ///
    /// # Errors
    ///
    /// Returns the [`FormatError`] of the embedded model. A test reads it, so
    /// a released binary does not return one.
    pub fn english() -> Result<&'static Self, &'static FormatError> {
        LazyLock::force(&ENGLISH_TAGGER).as_ref()
    }

    /// Reads a tagger from the bytes of a model file.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] when the file is not a model, or the model is
    /// not a Penn Treebank model of the `runes` feature template.
    pub fn from_bytes(data: &[u8]) -> Result<Self, FormatError> {
        let model = Model::parse(data)?;
        if model.meta("tagset").is_some_and(|tagset| tagset != "penn") {
            return Err(FormatError::Unsupported("the tagset is not `penn`"));
        }
        if model.meta("template") != Some("1") {
            return Err(FormatError::Unsupported(
                "the feature template is not `runes`",
            ));
        }
        Ok(Self { model })
    }

    /// The tokens of `sentence`, each with its tag.
    ///
    /// The tags of the two words before a word are part of what the model
    /// reads, so `sentence` should be one sentence.
    #[must_use]
    pub fn tag<'a>(&'a self, sentence: &'a str) -> Vec<Tagged<'a>> {
        self.tag_with(sentence, Self::tag_words)
    }

    /// The tokens of `sentence`, each with its tag, where `is_code` marks the
    /// tokens that read a code span.
    ///
    /// A code span stands for a thing, so the model reads the noun `name` in
    /// its place, with the words around it in context.
    /// The tag of the span is `NN`, which the corrections read as well.
    /// The square brackets of an intra-doc link, as in ``[`Name`]``, belong
    /// to the span.
    #[must_use]
    pub fn tag_code<'a>(
        &'a self,
        sentence: &'a str,
        is_code: impl Fn(&Range<usize>) -> bool,
    ) -> Vec<Tagged<'a>> {
        let ranges = tokens::with_link_brackets(sentence, &tokens(sentence), &is_code);
        let code: Vec<bool> = ranges.iter().map(&is_code).collect();
        let words: Vec<&str> =
            ranges
                .iter()
                .zip(&code)
                .map(|(range, code)| {
                    if *code { CODE_NOUN } else { sentence.get(range.clone()).unwrap_or_default() }
                })
                .collect();
        let mut tags = self.model_tags(&words);
        for (tag, code) in tags.iter_mut().zip(&code) {
            if *code {
                *tag = "NN";
            }
        }
        corrections::apply(&words, &mut tags);
        ranges
            .into_iter()
            .zip(tags)
            .map(|(range, tag)| Tagged { range, tag })
            .collect()
    }

    /// The tokens of `sentence` with the tags of the model alone.
    #[cfg(test)]
    pub(crate) fn tag_model<'a>(&'a self, sentence: &'a str) -> Vec<Tagged<'a>> {
        self.tag_with(sentence, Self::model_tags)
    }

    /// The tokens of `sentence`, each with the tag that `tag_words` gives it.
    fn tag_with<'a>(
        &'a self,
        sentence: &'a str,
        tag_words: fn(&'a Self, &[&'a str]) -> Vec<&'a str>,
    ) -> Vec<Tagged<'a>> {
        let ranges = tokens(sentence);
        let words: Vec<&str> = ranges
            .iter()
            .map(|range| sentence.get(range.clone()).unwrap_or_default())
            .collect();
        let tags = tag_words(self, &words);
        ranges
            .into_iter()
            .zip(tags)
            .map(|(range, tag)| Tagged { range, tag })
            .collect()
    }

    /// The words of `sentence` as prose's Treebank tokenizer cuts them, the
    /// way a title is tagged, each with its tag.
    ///
    /// The tags are the model's, with no correction, as prose gives them.
    #[must_use]
    pub fn tag_treebank(&self, sentence: &str) -> Vec<String> {
        let words = treebank::tokenize(sentence);
        let refs: Vec<&str> = words.iter().map(String::as_str).collect();
        self.model_tags(&refs)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The tag of each of `words`, which are already cut, after the
    /// corrections.
    #[must_use]
    pub fn tag_words<'a>(&'a self, words: &[&'a str]) -> Vec<&'a str> {
        let mut tags = self.model_tags(words);
        corrections::apply(words, &mut tags);
        tags
    }

    /// The tag the model gives each of `words`, which are already cut.
    fn model_tags<'a>(&'a self, words: &[&'a str]) -> Vec<&'a str> {
        let context: Vec<Cow<'_, str>> = [
            Cow::Borrowed(features::START),
            Cow::Borrowed(features::START2),
        ]
        .into_iter()
        .chain(words.iter().map(|word| features::normalize(word)))
        .chain([Cow::Borrowed(features::END), Cow::Borrowed(features::END2)])
        .collect();
        let mut previous = features::START;
        let mut before = features::START2;
        let mut buffers = ScoreBuffers::default();
        let mut tags = Vec::with_capacity(words.len());
        for (index, word) in words.iter().enumerate() {
            let window = features::Window {
                context: &context,
                at: index + 2,
                word,
                previous,
                before,
            };
            let tag = self.tag_one(&window, &mut buffers);
            tags.push(tag);
            before = previous;
            previous = tag;
        }
        tags
    }

    /// The tag of one word.
    fn tag_one<'a>(
        &'a self,
        window: &features::Window<'_, 'a>,
        buffers: &mut ScoreBuffers,
    ) -> &'a str {
        if let Some(tag) = Self::fixed(window.word).or_else(|| self.model.tag_for(window.word)) {
            return tag;
        }
        if buffers.scores.is_empty() {
            buffers.scores.resize(self.model.class_count(), 0.0_f32);
        } else {
            buffers.scores.fill(0.0_f32);
        }
        features::for_each(window, &mut buffers.feature, |feature| {
            self.model.accumulate(feature, &mut buffers.scores);
        });
        self.model.best(&buffers.scores).unwrap_or("")
    }

    /// The tag of a word the model never decides: a hyphen, an emoticon, a
    /// handle, a trace mark or a bracket.
    fn fixed(word: &str) -> Option<&str> {
        match word {
            "-" => Some("-"),
            _ if tokens::is_emoticon(word) => Some("SYM"),
            _ if word.starts_with('@') => Some("NN"),
            _ if TRACE.is_match(word) => Some("-NONE-"),
            _ if is_bracket(word) => Some(word),
            _ => None,
        }
    }
}
