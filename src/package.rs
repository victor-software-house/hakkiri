//! A package pinned by `url` and `sha256`.
//! It is downloaded once, checked, and unpacked into the cache folder for its
//! hash.
//! Every later run reads it from there.
//!
//! The cache keeps the package as its zip laid it out, so a Vale package keeps
//! its `.vale.ini`, its `meta.json` and its vocabularies where Vale puts them.

use std::{
    collections::BTreeSet,
    env,
    fmt::Write as _,
    fs::{self, File},
    hash::{BuildHasher as _, Hasher as _, RandomState},
    io::{self, Cursor, Error as IoError, ErrorKind, Read},
    path::{Path, PathBuf},
    process,
    time::Duration,
};

use sha2::{Digest, Sha256};
use ureq::{Agent, Error as UreqError};
use zip::ZipArchive;

/// The largest download allowed, 32 MiB.
const MAX_DOWNLOAD: u64 = 32 * 1024 * 1024;

/// The largest package allowed once unpacked, 128 MiB.
const MAX_UNPACKED: u64 = 128 * 1024 * 1024;

/// How long each phase before the body may take: the name lookup, the
/// connection to the server, and its response headers. Each redirect starts
/// them again.
const BEFORE_BODY_TIMEOUT: Duration = Duration::from_secs(30);

/// How long reading the body may take once the headers are in: 300 seconds.
/// That lets a 32 MiB package finish at about 110 KB/s.
const BODY_TIMEOUT: Duration = Duration::from_secs(300);

/// A zip that has passed the checks that need no file written.
type Archive = ZipArchive<Cursor<Vec<u8>>>;

/// The package folder of the package `url` names, fetched into the cache folder
/// when it is not there yet.
///
/// `cache_dir` is the cache folder, or the per-user default when it is `None`.
/// The folder is the `styles` folder of the package's one top folder, or the
/// unpacked zip when that top folder is itself a style.
///
/// # Errors
///
/// Returns a fault that includes the `url`, or the option when no cache folder
/// is known.
/// A fault is:
///
/// - a failed request;
/// - a download over 32 MiB or with another hash than `sha256`;
/// - a body that is not a zip;
/// - a file outside the package, or a link;
/// - no single top folder;
/// - an unpacked size over 128 MiB.
pub(crate) fn fetch(cache_dir: Option<&Path>, url: &str, sha256: &str) -> Result<PathBuf, String> {
    let cache = cache_folder(cache_dir)?;
    let folder = cache.join(sha256);
    if !folder.is_dir() {
        let body = download(url)?;
        let actual = hex(&Sha256::digest(&body));
        if actual != sha256 {
            return Err(format!(
                "`{url}` does not match its `sha256`: expected {sha256}, got {actual}"
            ));
        }
        install(&cache, &folder, url, body)?;
    }
    package_folder(&folder).map_err(|error| format!("`{url}`: {error}"))
}

/// The cache folder: `option`, or the per-user folder `hakkiri`, which is
/// `~/Library/Caches/hakkiri` on macOS and `$XDG_CACHE_HOME/hakkiri` or
/// `~/.cache/hakkiri` elsewhere. An unset or relative base is ignored.
fn cache_folder(option: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(folder) = option {
        return Ok(folder.to_path_buf());
    }
    let home = absolute_variable("HOME");
    let base = if cfg!(target_os = "macos") {
        home.map(|home| home.join("Library").join("Caches"))
    } else {
        absolute_variable("XDG_CACHE_HOME").or_else(|| home.map(|home| home.join(".cache")))
    };
    base.map(|base| base.join("hakkiri")).ok_or_else(|| {
        "no cache folder: set `--cache-dir` or `HAKKIRI_CACHE_DIR`, or HOME".to_owned()
    })
}

/// The value of the variable `name` when it is an absolute path.
fn absolute_variable(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// Downloads `url`, which fails when it answers an error status, outlasts
/// [`BEFORE_BODY_TIMEOUT`] or [`BODY_TIMEOUT`], or exceeds
/// [`MAX_DOWNLOAD`] bytes.
fn download(url: &str) -> Result<Vec<u8>, String> {
    let config = Agent::config_builder()
        .timeout_resolve(Some(BEFORE_BODY_TIMEOUT))
        .timeout_connect(Some(BEFORE_BODY_TIMEOUT))
        .timeout_recv_response(Some(BEFORE_BODY_TIMEOUT))
        .timeout_recv_body(Some(BODY_TIMEOUT))
        .build();
    let agent = Agent::new_with_config(config);
    let mut response = agent
        .get(url)
        .call()
        .map_err(|error| fetch_fault(url, &error))?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .map_err(|error| fetch_fault(url, &error))
}

/// The fault of a failed request.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "ureq::Error is non-exhaustive, and every other transport error renders as itself."
)]
fn fetch_fault(url: &str, error: &UreqError) -> String {
    match error {
        UreqError::StatusCode(code) => {
            format!("could not fetch `{url}`: the server answered {code}")
        }
        UreqError::BodyExceedsLimit(_) => format!("`{url}` is over 32 MiB"),
        _ => format!("could not fetch `{url}`: {error}"),
    }
}

/// The lowercase hex of `bytes`.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Checks the zip in `body`, unpacks it into a new folder of its own in
/// `cache`, and renames that folder to `folder`. A run that fetches at the same
/// time may win the rename, and then its folder is the one used. Only the
/// folder this run made is ever removed.
fn install(cache: &Path, folder: &Path, url: &str, body: Vec<u8>) -> Result<(), String> {
    let mut archive = ZipArchive::new(Cursor::new(body))
        .map_err(|error| format!("`{url}` is not a zip: {error}"))?;
    check_names(&mut archive, url)?;
    fs::create_dir_all(cache).map_err(|error| {
        format!(
            "cannot create the cache folder `{}`: {error}",
            cache.display()
        )
    })?;
    let staging = staging_folder(cache)?;
    if let Err(fault) = unpack(&mut archive, &staging, url) {
        let _ = fs::remove_dir_all(&staging);
        return Err(fault);
    }
    match fs::rename(&staging, folder) {
        Ok(()) => Ok(()),
        Err(_) if folder.is_dir() => {
            let _ = fs::remove_dir_all(&staging);
            Ok(())
        }
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            Err(format!(
                "cannot move the package into `{}`: {error}",
                folder.display()
            ))
        }
    }
}

/// Creates an empty folder in `cache` under a name that no other run uses.
/// The name has the process id and a random number.
/// So two runs with one process id, such as containers that share a cache,
/// still differ.
/// `create_dir` fails when the name exists, so a folder another run made is
/// never reused.
fn staging_folder(cache: &Path) -> Result<PathBuf, String> {
    loop {
        let random = RandomState::new().build_hasher().finish();
        let staging = cache.join(format!(".unpacking-{}-{random:016x}", process::id()));
        match fs::create_dir(&staging) {
            Ok(()) => return Ok(staging),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(format!(
                    "cannot create a folder in the cache folder `{}`: {error}",
                    cache.display()
                ));
            }
        }
    }
}

/// Rejects a zip with a name outside the package, a link, a file at its root,
/// or other than one top folder.
fn check_names(archive: &mut Archive, url: &str) -> Result<(), String> {
    let mut tops = BTreeSet::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| format!("`{url}` is not a zip: {error}"))?;
        let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
        let path = entry
            .enclosed_name()
            .ok_or_else(|| format!("`{url}` has an entry outside the package: `{name}`"))?;
        let mut parts = path.components();
        let top = parts.next().map(|part| part.as_os_str().to_owned());
        let root_file = parts.next().is_none() && !entry.is_dir();
        match (entry.is_symlink(), root_file) {
            (true, _) => return Err(format!("`{url}` contains a link: `{name}`")),
            (false, true) => {
                return Err(format!(
                    "`{url}` contains a file at its root, `{name}`: a package has one top folder"
                ));
            }
            (false, false) => tops.extend(top),
        }
    }
    match tops.len() {
        1 => Ok(()),
        count => Err(format!(
            "`{url}` contains {count} top folders: a package has one top folder"
        )),
    }
}

/// Writes the files of `archive` under `staging`, and rejects a zip that
/// unpacks to over [`MAX_UNPACKED`] bytes.
fn unpack(archive: &mut Archive, staging: &Path, url: &str) -> Result<(), String> {
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("`{url}` is not a zip: {error}"))?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let target = staging.join(relative);
        let written = if entry.is_dir() {
            fs::create_dir_all(&target)
        } else {
            let parent = target.parent().unwrap_or(staging);
            fs::create_dir_all(parent).and_then(|()| {
                let mut file = File::create(&target)?;
                let room = MAX_UNPACKED.saturating_sub(total).saturating_add(1);
                let count = io::copy(&mut (&mut entry).take(room), &mut file)?;
                total = total.saturating_add(count);
                Ok(())
            })
        };
        written.map_err(|error| format!("cannot unpack `{url}` into the cache: {error}"))?;
        if total > MAX_UNPACKED {
            return Err(format!("`{url}` unpacks to over 128 MiB"));
        }
    }
    Ok(())
}

/// The folder of `folder` that contains the styles: the `styles` folder of its
/// one top folder, or `folder` itself when that top folder is a style.
fn package_folder(folder: &Path) -> io::Result<PathBuf> {
    let top = fs::read_dir(folder)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .ok_or_else(|| IoError::other("the package contains no folder"))?;
    let styles = top.join("styles");
    Ok(if styles.is_dir() { styles } else { folder.to_path_buf() })
}

#[cfg(test)]
mod tests;
