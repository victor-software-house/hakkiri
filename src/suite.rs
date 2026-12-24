//! `hakkiri test`: find the files that hold cases, run each case, and say which
//! rules no case made flag anything.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::{fs, path};

use hakkiri::alert::Alert;
use hakkiri::rule::{LoadError, Rule, TestCase, alert_lines, cases_from_text, rule_name};
use hakkiri::{Language, engine, parse, parse_ignoring};

use crate::cli::{OnUnknown, TestArgs};
use crate::config::{self, Project};
use crate::files::{FIRST_LINE, file_language, is_skipped, languages_of};
use crate::report::{CaseResult, Coverage, Failure, Tests, Uncovered};
use crate::run::lint_planned;

/// The suffix of a file that contains only cases.
const TEST_FILE: &str = ".test.yml";

/// Runs `test`.
pub(crate) fn test(args: &TestArgs) -> Tests {
    let (files, mut failures) = find(&args.paths, &|_| false, &|_| true);
    let mut runner = Runner {
        config: args.config.clone(),
        cache_dir: args.cache_dir.clone(),
        project: None,
        rules: HashMap::new(),
        results: Vec::new(),
        files: 0,
        fired: HashSet::new(),
    };
    for file in &files {
        if let Err(failure) = runner.file(file) {
            failures.push(failure);
        }
    }
    if runner.results.is_empty() {
        failures.push(Failure::file(
            &paths_shown(&args.paths),
            "no case found: a rule file with `tests` or a `*.test.yml` file holds them",
        ));
    }
    let uncovered = if args.coverage {
        let (rule_files, rule_failures) = find(&args.paths, &skips_inert, &is_rule_file);
        failures.extend(rule_failures);
        let mut named: Vec<(String, Vec<String>)> = Vec::new();
        for file in &rule_files {
            let Ok((name, _)) = runner.style_of(file) else {
                continue;
            };
            match named.iter_mut().find(|(known, _)| *known == name) {
                Some((_, files)) => files.push(plain(file)),
                None => named.push((name, vec![plain(file)])),
            }
        }
        named
            .into_iter()
            .filter(|(name, _)| !runner.fired.contains(name))
            .map(|(rule, files)| Uncovered {
                rule,
                files: if files.len() > 1 { files } else { Vec::new() },
            })
            .collect()
    } else {
        Vec::new()
    };
    let coverage = if args.coverage { Coverage::Measured } else { Coverage::Skipped };
    Tests::new(runner.files, runner.results, uncovered, failures, coverage)
}

/// `path` as a report prints it: `/` between the parts and no `.` part.
fn plain(path: &Path) -> String {
    path.components()
        .filter(|part| !matches!(part, Component::CurDir))
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The paths a run was given, as a failure names them.
fn paths_shown(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        ".".to_owned()
    } else {
        paths
            .iter()
            .map(|path| plain(path))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Whether a walk leaves a folder called `name` alone when it lists rules.
/// A dot or an underscore folder contains what the style loader ignores.
fn skips_inert(name: &str) -> bool {
    name.starts_with('.') || name.starts_with('_')
}

/// The `.yml` files in or at `paths`, in sorted order, and the paths that could
/// not be read.
///
/// A file is taken as given.
/// A walk skips a folder when it is a dot folder, when `inert` returns true, or
/// when `check`'s walk skips it.
/// The folder it was given is never skipped.
/// A walk keeps a file when `keep` returns true.
fn find(
    paths: &[PathBuf],
    inert: &dyn Fn(&str) -> bool,
    keep: &dyn Fn(&Path) -> bool,
) -> (Vec<PathBuf>, Vec<Failure>) {
    let roots = if paths.is_empty() { vec![PathBuf::from(".")] } else { paths.to_vec() };
    let mut found = Vec::new();
    let mut failures = Vec::new();
    for root in roots {
        match fs::metadata(&root) {
            Ok(meta) if meta.is_dir() => walk(&root, inert, keep, &mut found, &mut failures),
            Ok(_) => {
                if keep(&root) {
                    found.push(root);
                }
            }
            Err(error) => failures.push(Failure::file(&plain(&root), error.to_string())),
        }
    }
    found.sort();
    found.dedup();
    (found, failures)
}

/// Adds the `.yml` files under `directory` that `keep` accepts to `found`.
fn walk(
    directory: &Path,
    inert: &dyn Fn(&str) -> bool,
    keep: &dyn Fn(&Path) -> bool,
    found: &mut Vec<PathBuf>,
    failures: &mut Vec<Failure>,
) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            failures.push(Failure::file(&plain(directory), error.to_string()));
            return;
        }
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !name.starts_with('.') && !inert(&name) && !is_skipped(&entry.file_name()) {
                walk(&path, inert, keep, found, failures);
            }
        } else if path.extension().is_some_and(|extension| extension == "yml") && keep(&path) {
            found.push(path);
        }
    }
}

/// Whether the text has a top-level `key:` line.
fn has_key(text: &str, key: &str) -> bool {
    text.lines().any(|line| line.starts_with(key))
}

/// Whether `file` is a rule file: YAML that has `extends`, and is not a test
/// file.
fn is_rule_file(file: &Path) -> bool {
    !file.to_string_lossy().ends_with(TEST_FILE)
        && fs::read_to_string(file).is_ok_and(|text| has_key(&text, "extends:"))
}

/// `file` made absolute, with its `.` and `..` parts folded away and its
/// symlinks left alone, as Go's `filepath.Abs` does for Vale.
///
/// The fold ignores symlinks on purpose.
/// `a/link/../b` is `a/b` even when `link` points elsewhere, where the
/// operating system would step out of the link's target.
///
/// A rule's text, name and package all come from this one path, so they refer
/// to one file.
/// The style loader takes a rule's name from the folder it was given.
/// So a style folder that is a symlink keeps the name of the link.
fn absolute(file: &Path) -> Option<PathBuf> {
    let mut clean = PathBuf::new();
    for part in path::absolute(file).ok()?.components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => clean.push(part),
        }
    }
    Some(clean)
}

/// Where a case runs.
enum Setup<'a> {
    /// Against this rule alone.
    Rule(&'a Rule),
    /// Against the rule file at this path alone.
    File(PathBuf),
    /// Through the project config.
    Project,
}

/// What a run has done so far.
struct Runner {
    config: Option<PathBuf>,
    /// The folder that keeps fetched packages, or the per-user default.
    cache_dir: Option<PathBuf>,
    /// The project config, read when the first case needs it.
    project: Option<Result<Project, String>>,
    /// The rule files cases named, read once.
    rules: HashMap<PathBuf, Result<Rule, String>>,
    results: Vec<CaseResult>,
    /// The files that held cases.
    files: usize,
    /// The rules that flagged something in some case.
    fired: HashSet<String>,
}

/// A load error on one line.
fn one_line(error: &LoadError) -> String {
    error.to_string().replace('\n', "; ")
}

/// Why a rule's cases did not run: its load error, on one line.
/// For a rule hakkiri cannot run, the text starts with a note that its cases
/// did not run at all.
fn not_run(error: &LoadError) -> String {
    if error.is_unrunnable() {
        format!("its cases did not run: {}", one_line(error))
    } else {
        one_line(error)
    }
}

impl Runner {
    /// Reads the cases of `file` and runs each one.
    ///
    /// # Errors
    ///
    /// Returns why the file's cases could not be read.
    fn file(&mut self, file: &Path) -> Result<(), Failure> {
        let shown = plain(file);
        let unread = |message: String| Failure::file(&shown, message);
        let folded =
            absolute(file).ok_or_else(|| unread("the path has no absolute form".to_owned()))?;
        if shown.ends_with(TEST_FILE) {
            let text = fs::read_to_string(&folded).map_err(|error| unread(error.to_string()))?;
            let cases = cases_from_text(&shown, &text).map_err(|error| unread(one_line(&error)))?;
            self.run_all(file, &cases, None);
            return Ok(());
        }
        let text = fs::read_to_string(&folded).map_err(|error| unread(error.to_string()))?;
        if !has_key(&text, "extends:") || !has_key(&text, "tests:") {
            return Ok(());
        }
        let (name, package) = self.style_of(file).map_err(unread)?;
        let search = self.search(&package);
        let rule = Rule::from_text_searching(&name, &shown, &text, &package, &search, &[])
            .map_err(|error| unread(not_run(&error)))?;
        let cases = rule.tests.clone();
        self.run_all(file, &cases, Some(&rule));
        Ok(())
    }

    /// Runs `cases`, read from `file`, each against `own` when it is given.
    fn run_all(&mut self, file: &Path, cases: &[TestCase], own: Option<&Rule>) {
        if cases.is_empty() {
            return;
        }
        self.files += 1;
        for case in cases {
            let setup = match (own, &case.rule) {
                (Some(rule), _) => Setup::Rule(rule),
                (None, Some(rule)) => {
                    Setup::File(file.parent().unwrap_or_else(|| Path::new(".")).join(rule))
                }
                (None, None) => Setup::Project,
            };
            let outcome = self.lint(case, setup);
            let result = self.result(file, case, outcome);
            self.results.push(result);
        }
    }

    /// The result of `case` given what linting it gave.
    fn result(
        &mut self,
        file: &Path,
        case: &TestCase,
        outcome: Result<Vec<Alert>, String>,
    ) -> CaseResult {
        let mut result = CaseResult {
            file: plain(file),
            name: case.name.clone(),
            passed: false,
            reason: None,
            error: None,
            got: None,
            want: None,
            about: case.about.clone(),
        };
        match outcome {
            Err(error) => result.error = Some(error),
            Ok(alerts) => {
                self.fired
                    .extend(alerts.iter().map(|alert| alert.rule.clone()));
                let got = alert_lines(&alerts);
                result.reason = case.verdict(&got);
                result.passed = result.reason.is_none();
                if !result.passed {
                    result.got = Some(got);
                    result.want.clone_from(&case.want);
                }
            }
        }
        result
    }

    /// The alerts `case` gets under `setup`, or why it could not run.
    fn lint(&mut self, case: &TestCase, setup: Setup<'_>) -> Result<Vec<Alert>, String> {
        let name = format!("input.{}", case.format);
        // The language of the input is the file's: its path, else the
        // interpreter on its first line.
        let own = file_language(&name, || {
            case.input
                .as_bytes()
                .iter()
                .take(FIRST_LINE)
                .copied()
                .collect()
        });
        let known = own.and_then(Language::of);
        // An isolated case reads a format that no reader reads as plain text.
        let by_extension = known.unwrap_or(Language::Text);
        match setup {
            Setup::Rule(rule) => {
                let tree = parse(by_extension, &case.input)
                    .map_err(|error| error.to_string())
                    .and_then(readable)?;
                lint_alone(rule, &tree, case, own)
            }
            Setup::File(path) => {
                let tree = parse(by_extension, &case.input)
                    .map_err(|error| error.to_string())
                    .and_then(readable)?;
                let rule = self.rule_at(&path)?;
                lint_alone(rule, &tree, case, own)
            }
            Setup::Project => {
                let project = self.project()?;
                if project
                    .ignore
                    .decide(Path::new(&name))
                    .is_some_and(|decision| decision.ignored)
                {
                    return Ok(Vec::new());
                }
                let Some(plan) = project.plan(&name) else {
                    return Ok(Vec::new());
                };
                // A case reads as `check` reads a selected file: first a
                // `formats` entry, then the reader of its language, then the
                // `on_unknown` setting.
                let mapped = project.mapped_language(&name);
                let language = match mapped.or(known) {
                    Some(language) => language,
                    None => match project.options.on_unknown.unwrap_or_default() {
                        OnUnknown::Text => Language::Text,
                        OnUnknown::Warn | OnUnknown::Ignore => return Ok(Vec::new()),
                        OnUnknown::Error => {
                            return Err(format!("no reader reads the format `{}`", case.format));
                        }
                    },
                };
                let tree = parse_ignoring(
                    language,
                    &case.input,
                    &plan.block_ignores,
                    &plan.token_ignores,
                )
                .map_err(|error| error.to_string())
                .and_then(readable)?;
                if !plan.unrunnable.is_empty() {
                    let names: Vec<&str> = plan
                        .unrunnable
                        .iter()
                        .map(|rule| rule.name.as_str())
                        .collect();
                    return Err(format!(
                        "the config runs a rule hakkiri cannot run, so this case did not run: {}",
                        names.join(", ")
                    ));
                }
                // The languages are the file's own, and its reader's when
                // `formats` chose the reader, as `check` gives them.
                let languages = languages_of(own, mapped);
                let mut alerts = lint_planned(&plan, &tree, &case.input, &languages)?;
                alerts.retain(|alert| project.level.is_none_or(|lowest| alert.level >= lowest));
                Ok(alerts)
            }
        }
    }

    /// The project config, read once.
    fn project(&mut self) -> Result<&Project, String> {
        let (config, cache_dir) = (self.config.as_deref(), self.cache_dir.as_deref());
        self.project
            .get_or_insert_with(|| {
                config::resolve(config)
                    .and_then(|path| config::load(&path, cache_dir))
                    .map_err(|error| one_line(&error))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The packages of the project config, which name a rule file by the style
    /// folder it sits in. None when there is no readable config.
    fn packages(&mut self) -> Vec<PathBuf> {
        self.project()
            .map_or_default(|project| project.packages.clone())
    }

    /// The name and the package of the rule at `file`, as the style loader
    /// gives them.
    ///
    /// Under a package of the project config, the style is the first folder
    /// below the package.
    /// The folders after it join the name.
    /// Elsewhere the style is the folder that contains the file, as Vale does
    /// for an isolated rule.
    ///
    /// The path is made absolute with symlinks left alone, so a style folder
    /// that is a link keeps the name of the link.
    ///
    /// A folder above the file is the package when its real path is one of the
    /// config's.
    /// Those are real paths, so a project reached through a link gets the same
    /// rule names as under `check`.
    ///
    /// # Errors
    ///
    /// Returns why the rule has no name.
    fn style_of(&mut self, file: &Path) -> Result<(String, PathBuf), String> {
        let packages = self.packages();
        let absolute = absolute(file).ok_or("the path cannot be made absolute")?;
        let candidates = [Some(absolute.clone()), fs::canonicalize(file).ok()];
        for candidate in candidates.iter().flatten() {
            for package in candidate.ancestors().skip(1) {
                if !fs::canonicalize(package).is_ok_and(|real| packages.contains(&real)) {
                    continue;
                }
                let Ok(relative) = candidate.strip_prefix(package) else {
                    continue;
                };
                let mut parts = relative.components();
                if let (Some(first), Some(_)) = (parts.next(), parts.next()) {
                    let style = package.join(first);
                    return Ok((rule_name(&style, candidate)?, package.to_path_buf()));
                }
            }
        }
        let style = absolute.parent().ok_or("the rule has no style folder")?;
        let package = style.parent().ok_or("the rule has no package")?;
        Ok((rule_name(style, &absolute)?, package.to_path_buf()))
    }

    /// The rule file at `path`, read once.
    fn rule_at(&mut self, path: &Path) -> Result<&Rule, String> {
        if !self.rules.contains_key(path) {
            let read = self.read_rule(path);
            self.rules.insert(path.to_path_buf(), read);
        }
        self.rules
            .get(path)
            .ok_or_else(|| format!("{}: the rule was not kept", plain(path)))?
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Reads the rule file at `path`.
    fn read_rule(&mut self, path: &Path) -> Result<Rule, String> {
        let shown = plain(path);
        let folded =
            absolute(path).ok_or_else(|| format!("{shown}: the path has no absolute form"))?;
        let text = fs::read_to_string(&folded).map_err(|error| format!("{shown}: {error}"))?;
        let (name, package) = self
            .style_of(path)
            .map_err(|message| format!("{shown}: {message}"))?;
        let search = self.search(&package);
        Rule::from_text_searching(&name, &shown, &text, &package, &search, &[])
            .map_err(|error| not_run(&error))
    }

    /// The package folders a rule looks its parent up in.
    /// Those are the folders of the project config, and the rule's own package
    /// when the config does not list it.
    fn search(&mut self, package: &Path) -> Vec<PathBuf> {
        let mut search = self.packages();
        if !search.iter().any(|known| known == package) {
            search.insert(0, package.to_path_buf());
        }
        search
    }
}

/// `tree`, or why a case with it cannot run.
/// A case cannot run when its front matter is not YAML, TOML or JSON that its
/// parser reads.
/// `check` fails a file for the same reason.
fn readable(tree: hakkiri::Tree) -> Result<hakkiri::Tree, String> {
    match tree.front_matter_fault {
        Some(fault) => Err(format!("front matter: {fault}")),
        None => Ok(tree),
    }
}

/// Lints the case's input, a file in the language `own`, with `rule` alone, at
/// every level.
fn lint_alone(
    rule: &Rule,
    tree: &hakkiri::Tree,
    case: &TestCase,
    own: Option<&'static langdex::Language>,
) -> Result<Vec<Alert>, String> {
    engine::lint(&[rule], tree, &case.input, own.as_slice()).map_err(|error| error.to_string())
}
