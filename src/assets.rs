//! Built-in Vale rule definitions embedded at compile time.

/// Built-in `Vale.Repetition` rule file.
pub(crate) const VALE_REPETITION: &str = include_str!("assets/vale_repetition.yml");

/// Built-in `Vale.Spelling` rule file.
pub(crate) const VALE_SPELLING: &str = include_str!("assets/vale_spelling.yml");
