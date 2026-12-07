//! The `formats` key: which reader a file gets when its extension is not the
//! one that names it, or when no extension names one.

use std::collections::BTreeMap;
use std::path::Path;

use globset::GlobSet;
use hakkiri::Language;

use crate::config::glob_set;

/// A key that contains one of these is a glob, as in Vale's `[formats]`.
const GLOB_MARKS: [char; 4] = ['*', '?', '[', '{'];

/// One `formats` entry: the language it gives, and its matcher when the key is
/// a glob.
#[derive(Debug)]
struct Entry {
    language: Language,
    glob: Option<GlobSet>,
}

/// The `formats` of a config, which map an extension, a file name or a glob to
/// a reader.
#[derive(Debug, Default)]
pub(crate) struct Formats {
    /// The entries by key, in the order of the keys as text.
    entries: BTreeMap<String, Entry>,
}

impl Formats {
    /// Adds the entry `key` with the reader `reader`, replacing an earlier
    /// entry of the same key.
    ///
    /// # Errors
    ///
    /// Returns why `key` is not a glob when it has a glob mark and does not
    /// compile.
    /// It also lists the readers when `reader` is not one of them.
    pub(crate) fn insert(&mut self, key: &str, reader: &str) -> Result<(), String> {
        let language = Language::from_reader(reader).ok_or_else(|| {
            let names = Language::ALL.map(Language::name);
            let (last, first) = names.split_last().unwrap_or((&"", &[]));
            format!(
                "`{reader}` is not a language hakkiri reads: use {} or {last}",
                first.join(", ")
            )
        })?;
        let glob = if key.contains(GLOB_MARKS) || key.contains('/') {
            Some(glob_set(key)?)
        } else {
            None
        };
        self.entries
            .insert(key.to_owned(), Entry { language, glob });
        Ok(())
    }

    /// The reader the entries give the file at `path`, written relative to the
    /// project root with `/` separators, as Vale's `[formats]` does.
    ///
    /// An entry for the file's extension comes first.
    /// Then come the other entries in the order of their keys as text.
    /// Each is an entry whose key is the file's name, or a glob that matches
    /// its path by the rules of gitignore.
    pub(crate) fn language_of(&self, path: &str) -> Option<Language> {
        let extension = Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        if let Some(entry) = self.entries.get(extension) {
            return Some(entry.language);
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        self.entries.iter().find_map(|(key, entry)| {
            let hit = entry
                .glob
                .as_ref()
                .map_or_else(|| key == name, |glob| glob.is_match(path));
            hit.then_some(entry.language)
        })
    }
}

#[cfg(test)]
mod tests;
