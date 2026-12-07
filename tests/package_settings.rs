//! A package's settings file: the scenarios of the package-settings change.
//!
//! A package folder that has `.config/hakkiri.yaml` ships settings in the
//! format of the project config.
//! Each test writes a project in a temporary directory and runs the binary
//! there.
//!
//! The tests of packages a package lists start a small HTTP server on a local
//! port and serve zips built in the test.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

#[path = "package_settings/overrides.rs"]
mod overrides;
#[path = "package_settings/precedence.rs"]
mod precedence;

mod common;

#[path = "common/indent.rs"]
mod indent;

use std::collections::HashMap;
use std::error::Error;
use std::fmt::Write as _;
use std::io::{Cursor, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::{io, iter, thread};

use common::run;
use ctl_core::fixture::{Root, Suite};
use ctl_core::{formatdoc, indoc};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

type TestResult = Result<(), Box<dyn Error>>;

/// A rule that flags `very`.
const FILLER: &str = indoc! {"
    extends: existence
    message: \"Remove '%s'.\"
    level: warning
    scope: text
    ignorecase: true
    tokens:
      - very
"};

/// A rule that flags `good`.
const PLAIN: &str = indoc! {"
    extends: existence
    message: \"Drop '%s'.\"
    level: warning
    scope: text
    ignorecase: true
    tokens:
      - good
"};

/// The text every test lints: `very` starts at column 9 and `good` at 14.
const TEXT: &str = "This is very good.\n";

/// The alert of `very` in `file`, with the level `level`.
fn very(file: &str, level: &str) -> String {
    format!("{file}:1:9: {level} Team.Filler: Remove 'very'.")
}

/// A project of one text file, `a.md`, whose config is `config`.
/// It has the style `Team` in the package `pkg` and the style `Other` in `own`.
/// Each is a `styles` folder beside the `.config` folder of its settings.
fn project<'a>(suite: &'a Suite, name: &str, config: &str) -> Root<'a> {
    let root = suite.scenario(name);
    root.file("pkg/styles/Team/Filler.yml", FILLER);
    root.file("own/styles/Other/Plain.yml", PLAIN);
    root.file(".config/hakkiri.yaml", config);
    root.file("a.md", TEXT);
    root
}

/// `entries` as lines of a list under `packages`, each indented two spaces.
fn indented<S: AsRef<str>>(entries: &[S]) -> String {
    let mut out = String::new();
    for entry in entries {
        let _ = writeln!(out, "  {}", entry.as_ref());
    }
    out
}

/// The output lines of a `check` in `root`, with the exit status.
fn check(root: &Root<'_>) -> Result<(i32, Vec<String>, String), Box<dyn Error>> {
    let result = run(root.path(), &["check"], &[])?;
    let lines = result
        .lines()
        .iter()
        .map(|line| (*line).to_owned())
        .collect();
    Ok((result.code, lines, result.err))
}

/// A project that lists the packages `pkg` and `own`, whose settings hide
/// `very` in every Markdown file, and the files `a.md` and `docs/a.md`.
fn ignoring<'a>(suite: &'a Suite, name: &str, files: &str) -> Root<'a> {
    let root = project(
        suite,
        name,
        &formatdoc!(
            "
            packages:
              - path: pkg/styles
              - path: own/styles
            files:
            {files}"
        ),
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.md':
                styles: [Team, Other]
                token_ignores: ['(very)']
        "},
    );
    root.file("docs/a.md", TEXT);
    root
}

/// A rule that flags `GitHub` and `Kubernetes`, and the text that has both.
const TERMS: &str = indoc! {"
    extends: existence
    message: \"Remove '%s'.\"
    level: warning
    scope: text
    tokens:
      - GitHub
      - Kubernetes
"};

/// What the server serves, by path.
type Routes = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// A server on a local port, whose routes can be added after it starts.
/// A zip lists the URL of the next one, so the port comes first.
struct Server {
    address: SocketAddr,
    routes: Routes,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    fn start() -> Result<Self, Box<dyn Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let routes: Routes = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let held = Arc::clone(&routes);
        let done = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            for stream in listener.incoming() {
                if done.load(Ordering::SeqCst) {
                    break;
                }
                if let Ok(stream) = stream {
                    let _ = answer(stream, &held);
                }
            }
        });
        Ok(Self {
            address,
            routes,
            stop,
            thread: Some(thread),
        })
    }

    /// The URL of `path` on this server.
    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// Serves `body` at `path`.
    fn add(&self, path: &str, body: Vec<u8>) -> Result<(), Box<dyn Error>> {
        self.routes
            .lock()
            .map_err(|error| format!("the routes are poisoned: {error}"))?
            .insert(path.to_owned(), body);
        Ok(())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.address);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Reads one request from `stream` and writes the body of its route, or 404.
fn answer(mut stream: TcpStream, routes: &Routes) -> io::Result<()> {
    let mut request = Vec::new();
    let mut buffer = [0_u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        request.extend_from_slice(&buffer[..read]);
    }
    let text = String::from_utf8_lossy(&request);
    let path = text.split_whitespace().nth(1).unwrap_or("/");
    let body = routes.lock().ok().and_then(|held| held.get(path).cloned());
    match body {
        Some(body) => {
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )?;
            stream.write_all(&body)?;
        }
        None => write!(
            stream,
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )?,
    }
    stream.flush()
}

/// A zip with the top folder `Pkg`, a `styles` folder, and each of `files`
/// under `Pkg`.
fn package_zip(files: &[(&str, &str)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in iter::once(&("styles/.keep", "")).chain(files) {
        writer.start_file(format!("Pkg/{name}"), SimpleFileOptions::default())?;
        writer.write_all(text.as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

/// The lowercase hex SHA-256 of `bytes`.
fn sha256(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in Sha256::digest(bytes) {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Serves the zip `files` at `path`, and returns the `packages` entry for it.
fn serve(server: &Server, path: &str, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
    let zip = package_zip(files)?;
    let entry = formatdoc!(
        "
        - url: {}
            sha256: {}",
        server.url(path),
        sha256(&zip)
    );
    server.add(path, zip)?;
    Ok(entry)
}

/// Runs `check` in `root`, using a cache folder from `suite`.
fn check_cached(suite: &Suite, root: &Root<'_>, name: &str) -> Result<common::Run, Box<dyn Error>> {
    let cache = suite.scenario(name);
    let cache = cache
        .path()
        .to_str()
        .ok_or("the cache path is not UTF-8")?
        .to_owned();
    let envs = [
        ("HAKKIRI_CACHE_DIR", cache.as_str()),
        ("NO_PROXY", "127.0.0.1,localhost"),
        ("no_proxy", "127.0.0.1,localhost"),
    ];
    run(root.path(), &["check"], &envs)
}

/// A project whose config lists `entry` and reads `a.md`, with no `files`.
fn listing<'a>(suite: &'a Suite, name: &str, entries: &[&str]) -> Root<'a> {
    let root = suite.scenario(name);
    root.file(
        ".config/hakkiri.yaml",
        formatdoc!(
            "
            packages:
            {}",
            indented(entries)
        ),
    );
    root.file("a.md", TEXT);
    root
}

/// A chain of `length` packages, each listing the next, and the project that
/// lists the first.
/// The last package has a style, so a chain that loads draws an alert.
fn chain<'a>(
    suite: &'a Suite,
    server: &Server,
    name: &str,
    length: usize,
) -> Result<Root<'a>, Box<dyn Error>> {
    let mut next = serve(
        server,
        &format!("/p{length}.zip"),
        &[
            ("styles/Team/Filler.yml", FILLER),
            (
                ".config/hakkiri.yaml",
                indoc! {"
                    files:
                      '*.md': {styles: [Team]}
                "},
            ),
        ],
    )?;
    for index in (1..length).rev() {
        let settings = formatdoc!(
            "
            packages:
              {next}
        "
        );
        next = serve(
            server,
            &format!("/p{index}.zip"),
            &[(".config/hakkiri.yaml", &settings)],
        )?;
    }
    Ok(listing(suite, name, &[&next]))
}

#[test]
fn a_package_turns_a_style_on() -> TestResult {
    let suite = Suite::new("package-settings-on");
    let root = project(
        &suite,
        "on",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.md': {styles: [Team]}
        "},
    );
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("a.md", "warning"), "1 alert in 1 file".into()]);
    Ok(())
}

#[test]
fn a_package_with_no_settings_file_lints_no_file() -> TestResult {
    let suite = Suite::new("package-settings-none");
    let root = project(
        &suite,
        "none",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert!(
        lines.iter().all(|line| !line.contains("Team.Filler")),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn the_project_turns_off_a_rule_a_package_runs() -> TestResult {
    let suite = Suite::new("package-settings-off");
    let root = project(
        &suite,
        "off",
        indoc! {"
            packages:
              - path: pkg/styles
            files:
              'a.md': {Team.Filler: off}
        "},
    );
    root.file(
        "pkg/.config/hakkiri.yaml",
        indoc! {"
            files:
              '*.md': {styles: [Team], Team.Filler: warning}
        "},
    );
    root.file("b.md", TEXT);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("b.md", "warning"), "1 alert in 1 file".into()]);
    Ok(())
}

#[test]
fn a_rule_a_package_ships_off_stays_off_until_the_project_turns_it_on() -> TestResult {
    let suite = Suite::new("package-settings-opt-in");
    let settings = indoc! {"
        files:
          '*.md': {Team.Filler: off}
    "};
    let root = project(
        &suite,
        "off",
        indoc! {"
            packages:
              - path: pkg/styles
            files:
              '*.md': {styles: [Team]}
        "},
    );
    root.file("pkg/.config/hakkiri.yaml", settings);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert!(
        lines.iter().all(|line| !line.contains("Team.Filler")),
        "{lines:?}"
    );

    let root = project(
        &suite,
        "on",
        indoc! {"
            packages:
              - path: pkg/styles
            files:
              '*.md': {styles: [Team], Team.Filler: on}
        "},
    );
    root.file("pkg/.config/hakkiri.yaml", settings);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert_eq!(lines, [very("a.md", "warning"), "1 alert in 1 file".into()]);
    Ok(())
}

#[test]
fn the_projects_level_wins_and_the_packages_applies_when_the_project_has_none() -> TestResult {
    let suite = Suite::new("package-settings-level");
    let settings = indoc! {"
        level: error
        files:
          '*.md': {styles: [Team]}
    "};

    let root = project(
        &suite,
        "package",
        indoc! {"
        packages:
          - path: pkg/styles
    "},
    );
    root.file("pkg/.config/hakkiri.yaml", settings);
    let (code, lines, err) = check(&root)?;
    assert_eq!(code, 0, "{err}");
    assert!(
        lines.iter().all(|line| !line.contains("Team.Filler")),
        "{lines:?}"
    );

    let root = project(
        &suite,
        "project",
        indoc! {"
            level: suggestion
            packages:
              - path: pkg/styles
        "},
    );
    root.file("pkg/.config/hakkiri.yaml", settings);
    let (_, lines, err) = check(&root)?;
    assert_eq!(
        lines,
        [very("a.md", "warning"), "1 alert in 1 file".into()],
        "{err}"
    );
    Ok(())
}

#[test]
fn a_later_package_wins_over_an_earlier_one() -> TestResult {
    let suite = Suite::new("package-settings-order");
    for (name, order, level) in [
        ("first-a", "pkg, a, b", "suggestion"),
        ("first-b", "pkg, b, a", "error"),
    ] {
        let packages = indented(
            &order
                .split(", ")
                .map(|folder| format!("- path: {folder}/styles"))
                .collect::<Vec<_>>(),
        );
        let root = project(
            &suite,
            name,
            &formatdoc!(
                "
            packages:
            {packages}"
            ),
        );
        root.file("a/styles/.keep", "");
        root.file("b/styles/.keep", "");
        root.file(
            "a/.config/hakkiri.yaml",
            indoc! {"
                files:
                  '*.md': {Team.Filler: error}
            "},
        );
        root.file(
            "b/.config/hakkiri.yaml",
            indoc! {"
                files:
                  '*.md': {Team.Filler: suggestion}
            "},
        );
        let (code, lines, err) = check(&root)?;
        assert_eq!(code, i32::from(level == "error"), "{name}: {err}");
        assert_eq!(
            lines.first().map(String::as_str),
            Some(very("a.md", level).as_str()),
            "{name}: {lines:?}"
        );
    }
    Ok(())
}
