//! Finding the files a run lints: the files and directories it is given, and
//! the rules the config runs on each.

mod header;

use std::{
    cell::OnceCell,
    collections::{BTreeSet, HashSet},
    env,
    ffi::OsStr,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

use hakkiri::Language;
use ignore::{DirEntry, Error, Walk, WalkBuilder};

use crate::{
    cli::{OnUnknown, Reaction},
    config::{Plan, Project, leads_to},
    report::Failure,
};

/// The folders a walk never enters.
const SKIPPED: [&str; 2] = ["node_modules", ".git"];

/// Whether a walk never enters a folder named `name`.
pub(crate) fn is_skipped(name: &OsStr) -> bool {
    SKIPPED.iter().any(|skipped| name == *skipped)
}

/// One file to lint.
#[derive(Debug)]
pub(crate) struct Job<'a> {
    /// The path as the report prints it: relative to the current directory
    /// where it can be, with `/` separators.
    pub(crate) path: String,
    /// Where the file is.
    pub(crate) file: PathBuf,
    /// The reader that reads it.
    pub(crate) language: Language,
    /// The languages a scope may name in the nodes outside its fenced code
    /// blocks: its own, and its reader's when `formats` chose the reader.
    pub(crate) languages: Vec<&'static langdex::Language>,
    /// The rules that run on it.
    pub(crate) plan: Plan<'a>,
}

/// Why a selected file that no reader reads is not linted, when `on_unknown`
/// does not make it plain text.
const UNKNOWN: &str = "no reader reads this file, so it is not linted: map it in `formats`";

/// Why a file that no glob selects is not linted.
const UNSELECTED: &str = "no glob selects it, so it is not linted";

/// Why a generated file is not linted.
const GENERATED: &str = "its header has the marker `@generated`, so it is not linted";

/// How many bytes of a file decide whether it is binary.
const SNIFF: u64 = 8192;

/// Whether the file at `path` is binary: it has a null (NUL) byte in its first
/// 8192 bytes, as ripgrep and typos judge it.
/// A file that cannot be read is not binary here, and the run reports the
/// failure when it reads the file.
fn is_binary(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let mut head = Vec::new();
    file.take(SNIFF).read_to_end(&mut head).is_ok() && head.contains(&0)
}

/// How many bytes at the start of a file may hold the line that names its
/// interpreter.
pub(crate) const FIRST_LINE: usize = 4096;

/// The first 4096 bytes of the file at `path`, or none when it cannot be read:
/// the run reports the failure when it reads the file.
fn head(path: &Path) -> Vec<u8> {
    let mut head = Vec::new();
    if let Ok(file) = File::open(path) {
        // A read that fails midway leaves what it read.
        let _ = file
            .take(u64::try_from(FIRST_LINE).unwrap_or(u64::MAX))
            .read_to_end(&mut head);
    }
    head
}

/// The langdex language of a file.
/// It is the one its path `relative` to the project root gives.
/// Else it is the one the interpreter on the first line of `head` gives.
pub(crate) fn file_language(
    relative: &str,
    head: impl FnOnce() -> Vec<u8>,
) -> Option<&'static langdex::Language> {
    langdex::by_path(relative).or_else(|| langdex::by_first_line(&String::from_utf8_lossy(&head())))
}

/// The languages that decide the scopes of a file's rules: its own, and its
/// reader's when `mapped`, a `formats` entry, chose the reader.
pub(crate) fn languages_of(
    file: Option<&'static langdex::Language>,
    mapped: Option<Language>,
) -> Vec<&'static langdex::Language> {
    let mut languages: Vec<_> = file.into_iter().collect();
    if let Some(reader) = mapped.and_then(Language::langdex)
        && !languages.contains(&reader)
    {
        languages.push(reader);
    }
    languages
}

/// How a run chooses its files, and the `code_span_size` that overrides every
/// file's.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Options {
    /// Whether a walk skips what git ignores.
    pub(crate) gitignore: bool,
    /// Whether to lint the files whose header has the generated marker.
    pub(crate) generated: bool,
    /// What to do with a named file that is not linted.
    pub(crate) on_unmatched: Reaction,
    /// What to do with a selected file that no reader reads.
    pub(crate) on_unknown: OnUnknown,
    /// What to do with a pattern of `ignore` that decides no file.
    pub(crate) on_unused_ignore: Reaction,
    /// What to do with an entry of `ignore` that has no reason.
    pub(crate) on_missing_reason: Reaction,
    /// The words a code span counts as, from the flag or its variable, which
    /// win over the plan of each file.
    pub(crate) code_span_size: Option<u8>,
}

/// What a walk finds, in the order it finds it.
struct Finder<'a> {
    project: &'a Project,
    options: Options,
    current: Option<PathBuf>,
    seen: HashSet<String>,
    /// The named files already warned about.
    warned: HashSet<String>,
    /// The patterns of `ignore` that decided a file.
    decided: BTreeSet<usize>,
    found: Found<'a>,
}

/// The path as a report prints it: no `.` part unless that is all there is, and
/// `/` between the parts.
/// It is relative to `current` when it lies inside it.
fn display(path: &Path, current: Option<&Path>) -> String {
    let relative = current
        .and_then(|current| path.strip_prefix(current).ok())
        .unwrap_or(path);
    let shown = relative
        .components()
        .filter(|part| !matches!(part, Component::CurDir))
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    if shown.is_empty() { ".".to_owned() } else { shown }
}

impl<'a> Finder<'a> {
    /// Lints `file` when a glob selects it and a reader reads it.
    ///
    /// A file that `ignore` ignores is never linted, and one with the generated
    /// marker only when the run reads those.
    ///
    /// The reader is the one a `formats` entry gives, else the one of the
    /// file's language.
    /// The language is the one its path gives, else the one of the interpreter
    /// on its first line.
    ///
    /// A selected file that no reader reads is plain text, unless `on_unknown`
    /// is set to something else.
    /// A plain-text file with a NUL byte is binary and skipped, with no
    /// message.
    ///
    /// The job's languages are the file's own, and its reader's when `formats`
    /// chose the reader.
    /// The tree records the reader, and a scope may use either language.
    /// So `text.md` selects text in a `.txt` file that `formats` maps to `md`,
    /// and `text.txt` still does.
    fn file(&mut self, file: &Path, arrival: Arrival) {
        if let Some(job) = self.build_job(file, arrival) {
            self.found.jobs.push(job);
        }
    }

    fn build_job(&mut self, file: &Path, arrival: Arrival) -> Option<Job<'a>> {
        let named = arrival == Arrival::Named;
        let path = display(file, self.current.as_deref());
        let relative = self.project.relative(file)?;
        if self.is_ignored(&relative, &path, arrival) {
            return None;
        }
        let first = self.seen.insert(relative.clone());
        let mut plan = (first || named)
            .then(|| self.project.plan(&relative))
            .flatten()
            .or_else(|| {
                if named && !self.project.selects(&relative) {
                    self.not_linted(relative.clone(), &path, UNSELECTED);
                }
                None
            })?;
        let read = OnceCell::new();
        let start = || read.get_or_init(|| head(file));
        let own = file_language(&relative, || start().clone());
        let mapped = self.project.mapped_language(&relative);
        let reader = mapped.or_else(|| own.and_then(Language::of));
        let skip_generated = !self.options.generated
            && reader.is_some_and(|reader| header::is_generated(reader, start()));
        match (skip_generated, first) {
            (true, _) => {
                if named {
                    self.not_linted(relative, &path, GENERATED);
                }
                None
            }
            (false, false) => None,
            (false, true) => {
                if let Some(words) = self.options.code_span_size {
                    plan.code_span_size = words;
                }
                let language = self.resolve_language(&path, reader)?;
                (language != Language::Text || !is_binary(file)).then(|| Job {
                    path,
                    file: file.to_path_buf(),
                    language,
                    languages: languages_of(own, mapped),
                    plan,
                })
            }
        }
    }

    fn is_ignored(&mut self, relative: &str, path: &str, arrival: Arrival) -> bool {
        let project = self.project;
        let ignore = &project.ignore;
        ignore.decide(Path::new(relative)).is_some_and(|decision| {
            self.decided.insert(decision.pattern);
            if decision.ignored
                && arrival == Arrival::Named
                && let Some(entry) = ignore.patterns().get(decision.pattern)
            {
                let pattern = &entry.text;
                let why = format!("the ignore pattern `{pattern}` matches it, so it is not linted");
                self.not_linted(relative.to_owned(), path, &why);
            }
            decision.ignored
        })
    }

    fn resolve_language(&mut self, path: &str, reader: Option<Language>) -> Option<Language> {
        reader.or_else(|| match self.options.on_unknown {
            OnUnknown::Text => Some(Language::Text),
            OnUnknown::Warn => {
                self.found.warnings.push(format!("{path}: {UNKNOWN}"));
                None
            }
            OnUnknown::Error => {
                self.found.failures.push(Failure::file(path, UNKNOWN));
                None
            }
            OnUnknown::Ignore => None,
        })
    }

    /// Reports once that the named file `path` is not linted, and `why`.
    ///
    /// A walk may reach the file before the command line names it, so the
    /// report has a set of its own.
    fn not_linted(&mut self, relative: String, path: &str, why: &str) {
        if !self.warned.insert(relative) {
            return;
        }
        match self.options.on_unmatched {
            Reaction::Warn => self.found.warnings.push(format!("{path}: {why}")),
            Reaction::Error => self.found.failures.push(Failure::file(path, why)),
            Reaction::Ignore => {}
        }
    }

    /// Reports `message` about a line of the config's `ignore` list.
    fn about_list(&mut self, reaction: Reaction, line: Option<usize>, message: &str) {
        let config = &self.project.name;
        let line = line.map_or_default(|line| format!("line {line}: "));
        let message = format!("{line}ignore: {message}");
        match reaction {
            Reaction::Warn => self.found.warnings.push(format!("{config}: {message}")),
            Reaction::Error => self
                .found
                .failures
                .push(Failure::in_config(config, message)),
            Reaction::Ignore => {}
        }
    }

    /// Reports each entry of `ignore` that has no reason.
    fn missing_reasons(&mut self) {
        let project = self.project;
        for entry in project.ignore.reasonless() {
            let message = format!("the entry for `{}` has no `reason`", entry.text);
            self.about_list(self.options.on_missing_reason, entry.line, &message);
        }
    }

    /// Reports each pattern of `ignore` that decided no file, once a walk has
    /// covered the project root.
    fn unused_patterns(&mut self) {
        let reaction = self.options.on_unused_ignore;
        if reaction == Reaction::Ignore {
            return;
        }
        let project = self.project;
        let patterns = project.ignore.patterns();
        let unused: Vec<usize> = (0..patterns.len())
            .filter(|place| !self.decided.contains(place))
            .collect();
        for place in unused {
            let Some(pattern) = patterns.get(place) else {
                continue;
            };
            let why = if let Some((folder, by)) = project.ignore.ignored_folder(place) {
                let folder = folder.display();
                format!(
                    ", because `{by}` ignores the folder `{folder}`: ignore its files with `{folder}/*` instead, or remove it"
                )
            } else if self.behind_git(place) {
                ", because git already ignores what it matches, so remove it".to_owned()
            } else {
                ", so remove it".to_owned()
            };
            let message = format!("`{}` decides no file{why}", pattern.text);
            self.about_list(reaction, pattern.line, &message);
        }
    }

    /// Whether the unused pattern at `place` decides a file git ignores.
    ///
    /// It walks the path the pattern spells out from the project root, without
    /// git's rules, and stops at the first file the pattern decides.
    /// The answer is no for a match elsewhere, such as `dist` in a deeper
    /// folder, and for a pattern that opens with a wildcard.
    fn behind_git(&self, place: usize) -> bool {
        let list = &self.project.ignore;
        self.options.gitignore
            && list.patterns().get(place).is_some_and(|entry| {
                let spelled = entry.spelled();
                !spelled.as_os_str().is_empty() && {
                    let root = self.project.root();
                    let start = root.join(spelled);
                    let never_walked = start
                        .ancestors()
                        .take_while(|at| *at != root)
                        .any(|at| skips(root, self.project.packages(), at));
                    !never_walked
                        && self
                            .walker(&start, GitRules::Skip)
                            .flatten()
                            .filter(is_file)
                            .filter_map(|entry| list.decide(entry.path().strip_prefix(root).ok()?))
                            .any(|decision| decision.pattern == place)
                }
            })
    }

    /// The entries of `directory` in name order, without what [`skips`]
    /// matches, and without what git ignores under [`GitRules::Apply`].
    fn walker(&self, directory: &Path, rules: GitRules) -> Walk {
        let git = rules == GitRules::Apply;
        let root = self.project.root().to_path_buf();
        let packages = self.project.packages().to_vec();
        WalkBuilder::new(directory)
            .hidden(false)
            .ignore(false)
            .parents(git)
            .git_ignore(git)
            .git_global(git)
            .git_exclude(git)
            .sort_by_file_path(Path::cmp)
            .filter_entry(move |entry| {
                entry.depth() == 0
                    || !entry.file_type().is_some_and(|kind| kind.is_dir())
                    || !skips(&root, &packages, entry.path())
            })
            .build()
    }

    /// Walks the directory `directory` in name order.
    /// It leaves alone what [`skips`] matches.
    /// Unless the run reads them, it also leaves alone the files and folders
    /// that `.gitignore`, `.git/info/exclude` and the global git excludes
    /// ignore.
    fn walk(&mut self, directory: &Path) {
        let rules = if self.options.gitignore { GitRules::Apply } else { GitRules::Skip };
        for entry in self.walker(directory, rules) {
            match entry {
                Ok(entry) => {
                    if is_file(&entry) {
                        self.file(entry.path(), Arrival::Walked);
                    }
                }
                Err(error) => {
                    let mut inner = &error;
                    while let Error::WithDepth { err, depth: _ } = inner {
                        inner = err;
                    }
                    let at = if let Error::WithPath { path, err: _ } = inner {
                        path.as_path()
                    } else {
                        directory
                    };
                    let shown = display(at, self.current.as_deref());
                    self.found
                        .failures
                        .push(Failure::file(&shown, error.to_string()));
                }
            }
        }
    }
}

/// Whether a file path came directly from the command line or a directory walk.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Arrival {
    Named,
    Walked,
}

/// Whether a directory walk applies gitignore rules.
#[derive(Clone, Copy, Eq, PartialEq)]
enum GitRules {
    Apply,
    Skip,
}

/// Whether `entry` is a file, or a symlink to one.
fn is_file(entry: &DirEntry) -> bool {
    entry.file_type().is_some_and(|kind| kind.is_file()) || entry.path().is_file()
}

/// Whether a walk leaves the directory `path` alone.
/// It does for `node_modules`, `.git`, and a folder of a package.
/// It also does for a folder that is neither under the project `root` nor on
/// the way to it.
fn skips(root: &Path, packages: &[PathBuf], path: &Path) -> bool {
    path.file_name().is_some_and(is_skipped)
        || fs::canonicalize(path)
            .is_ok_and(|real| packages.contains(&real) || !leads_to(root, &real))
}

/// What a search found.
#[derive(Default)]
pub(crate) struct Found<'a> {
    /// The files to lint.
    pub(crate) jobs: Vec<Job<'a>>,
    /// The paths that could not be read.
    pub(crate) failures: Vec<Failure>,
    /// One line for each path given that is not linted, and for what the run
    /// finds wrong with the `ignore` list.
    pub(crate) warnings: Vec<String>,
    /// Whether any path given lies under the project root, or contains it.
    pub(crate) reached: bool,
}

/// The files to lint for `paths`, or for the current directory when it is
/// empty.
pub(crate) fn find<'a>(project: &'a Project, paths: &[PathBuf], options: Options) -> Found<'a> {
    let mut finder = Finder {
        project,
        options,
        current: env::current_dir().ok(),
        seen: HashSet::new(),
        warned: HashSet::new(),
        decided: BTreeSet::new(),
        found: Found::default(),
    };
    let roots = if paths.is_empty() { vec![PathBuf::from(".")] } else { paths.to_vec() };
    // Whether a walk covers the project root, so it saw every file.
    let mut whole = false;
    finder.missing_reasons();
    for root in roots {
        match fs::metadata(&root) {
            Ok(meta) if !project.reaches(&root, &meta) => finder.found.warnings.push(format!(
                "{}: outside the project root, so no glob matches it and it is not linted",
                display(&root, finder.current.as_deref())
            )),
            Ok(meta) if meta.is_dir() => {
                finder.found.reached = true;
                whole |= fs::canonicalize(&root).is_ok_and(|real| project.root().starts_with(real));
                finder.walk(&root);
            }
            Ok(_) => {
                finder.found.reached = true;
                finder.file(&root, Arrival::Named);
            }
            Err(error) => {
                finder.found.reached = true;
                let path = display(&root, finder.current.as_deref());
                finder
                    .found
                    .failures
                    .push(Failure::file(&path, error.to_string()));
            }
        }
    }
    if whole {
        finder.unused_patterns();
    }
    finder.found
}
