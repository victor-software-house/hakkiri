//! Built-in data tables, models, and Vale rule definitions embedded at
//! compile time.

/// Built-in `Vale.Repetition` rule file.
pub(crate) const VALE_REPETITION: &str = include_str!("assets/vale_repetition.yml");

/// Built-in `Vale.Spelling` rule file.
pub(crate) const VALE_SPELLING: &str = include_str!("assets/vale_spelling.yml");

/// Embedded English part-of-speech tagger model.
pub(crate) const TAGGER_MODEL: &[u8] = include_bytes!("assets/tagger/en.bin");

/// Named HTML5 character reference table.
pub(crate) const HTML5_ENTITIES: &str = include_str!("assets/entities/html5.tsv");

/// Built-in English Hunspell affix file.
pub(crate) const EN_US_AFF: &str = include_str!("assets/dictionary/en_US-web.aff");

/// Built-in English Hunspell dictionary file.
pub(crate) const EN_US_DIC: &str = include_str!("assets/dictionary/en_US-web.dic");

/// Dale-Chall familiar-word list for readability scoring.
pub(crate) const EASY_WORDS: &str = include_str!("assets/readability/easy-words.words");

/// Embedded English sentence-splitter model.
pub(crate) const SPLITTER_MODEL: &str = include_str!("assets/splitter/en.tsv");
