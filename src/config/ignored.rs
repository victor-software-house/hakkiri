//! The `ignore` list of the project's config: the files that no rule reads.
//!
//! The gitignore matcher of the `ignore` crate reads the patterns, so their
//! syntax, their order and a leading `!` mean what they mean to git.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ctl_core::input::{FieldPath, Input};
use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder, Glob};

use super::raw::Ignored;
use super::{Faults, line_of};

/// The key of the list, which a fault shows.
const KEY: &str = "ignore";

/// Something the config writes in the list, and its line.
#[derive(Debug)]
pub(crate) struct Listed {
    pub(crate) line: Option<usize>,
    pub(crate) text: String,
}

impl Listed {
    /// The pattern without its `!`, and without the `/` at either end.
    fn body(&self) -> &str {
        self.text.trim_start_matches('!').trim_matches('/')
    }

    /// The leading folders and names of the pattern that have no wildcard.
    pub(crate) fn spelled(&self) -> PathBuf {
        self.body()
            .split('/')
            .take_while(|part| !part.contains(['*', '?', '[', '{', '\\']))
            .collect()
    }
}

/// The patterns of `ignore`, in the order written.
#[derive(Debug)]
pub(crate) struct IgnoreList {
    matcher: Gitignore,
    patterns: Vec<Listed>,
    /// The place in `patterns` of each pattern, by its text.
    /// For a text written twice it is the later one, which decides.
    places: HashMap<String, usize>,
    /// The entries that need a reason and have none, each as the patterns it
    /// lists.
    reasonless: Vec<Listed>,
}

/// What the list decides for a path.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Decision {
    /// The place of the pattern that decided.
    pub(crate) pattern: usize,
    /// Whether the path is ignored, or a `!` pattern took it back.
    pub(crate) ignored: bool,
}

impl IgnoreList {
    /// Reads the `entries` that `input` writes, and adds a fault on the line
    /// of each pattern that is none.
    pub(super) fn read(entries: &[Ignored], input: &Input, faults: &mut Faults<'_>) -> Self {
        let mut builder = GitignoreBuilder::new("");
        let mut patterns = Vec::new();
        let mut places = HashMap::new();
        let mut reasonless = Vec::new();
        for (index, Ignored { paths, reason }) in entries.iter().enumerate() {
            let entry = FieldPath::root().key(KEY).index(index);
            if paths.is_empty() {
                let line = line_of(input, &entry);
                faults.add(line, KEY, "`paths` lists no pattern".to_owned());
            }
            for (item, path) in paths.iter().enumerate() {
                let line = line_of(input, &entry.clone().key("paths").index(item));
                let text = path.trim();
                if let Err(message) = add_pattern(&mut builder, text) {
                    faults.add(line, KEY, message);
                    continue;
                }
                places.insert(text.to_owned(), patterns.len());
                patterns.push(Listed {
                    line,
                    text: text.to_owned(),
                });
            }
            let explained = reason.as_ref().is_some_and(|text| !text.trim().is_empty());
            if !explained && paths.iter().any(|path| !path.trim().starts_with('!')) {
                reasonless.push(Listed {
                    line: line_of(input, &entry),
                    text: paths.join(", "),
                });
            }
        }
        let matcher = builder.build().unwrap_or_else(|error| {
            faults.add(None, KEY, format!("does not compile: {error}"));
            Gitignore::empty()
        });
        Self {
            matcher,
            patterns,
            places,
            reasonless,
        }
    }

    /// What the list decides for the file at `path`, relative to the project
    /// root, or `None` when no pattern matches it or a folder above it.
    ///
    /// The first folder from the root that is ignored decides, as in git, and
    /// then the last pattern that matches the file.
    pub(crate) fn decide(&self, path: &Path) -> Option<Decision> {
        let mut folders: Vec<&Path> = path
            .ancestors()
            .skip(1)
            .filter(|folder| !folder.as_os_str().is_empty())
            .collect();
        folders.reverse();
        let mut decision = None;
        for (at, is_folder) in folders
            .into_iter()
            .map(|folder| (folder, true))
            .chain([(path, false)])
        {
            match self.matcher.matched(at, is_folder) {
                Match::None => {}
                Match::Ignore(glob) => return self.decided_by(glob, MatchEffect::Ignore),
                Match::Whitelist(glob) => decision = self.decided_by(glob, MatchEffect::Keep),
            }
        }
        decision
    }

    fn decided_by(&self, glob: &Glob, effect: MatchEffect) -> Option<Decision> {
        self.places.get(glob.original()).map(|&pattern| Decision {
            pattern,
            ignored: effect == MatchEffect::Ignore,
        })
    }

    /// The first ignored folder on the way to what the `!` pattern at `place`
    /// takes back, and the pattern that ignores the folder.
    /// No file in such a folder comes back.
    pub(crate) fn ignored_folder(&self, place: usize) -> Option<(&Path, &str)> {
        let pattern = self.patterns.get(place)?;
        if !pattern.text.starts_with('!') {
            return None;
        }
        let spelled = pattern.spelled();
        let mut folders: Vec<&Path> = Path::new(pattern.body())
            .ancestors()
            .skip(1)
            .filter(|folder| !folder.as_os_str().is_empty() && spelled.starts_with(folder))
            .collect();
        folders.reverse();
        folders
            .into_iter()
            .find_map(|folder| match self.matcher.matched(folder, true) {
                Match::Ignore(glob) => Some((folder, glob.original())),
                Match::None | Match::Whitelist(_) => None,
            })
    }

    /// The patterns, in the order written: a [`Decision`] gives a place here.
    pub(crate) fn patterns(&self) -> &[Listed] {
        &self.patterns
    }

    /// The entries that need a reason and have none.
    pub(crate) fn reasonless(&self) -> &[Listed] {
        &self.reasonless
    }
}

/// Whether a matching ignore rule skips or re-includes the path.
#[derive(Clone, Copy, Eq, PartialEq)]
enum MatchEffect {
    Ignore,
    Keep,
}

/// Adds the pattern `text` to `builder`, or returns why it is none.
///
/// The matcher skips a comment and takes a lone `!` for every path, so each is
/// refused here.
fn add_pattern(builder: &mut GitignoreBuilder, text: &str) -> Result<(), String> {
    if text.starts_with('#') {
        return Err(format!(
            "`{text}` is a comment to git: write `\\#` for a name that starts with `#`"
        ));
    }
    if text.trim_start_matches('!').trim_matches('/').is_empty() {
        return Err(format!("`{text}` has no pattern"));
    }
    builder
        .add_line(None, text)
        .map_err(|error| format!("is not a pattern: {error}"))?;
    Ok(())
}
