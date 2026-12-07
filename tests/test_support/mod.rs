//! Test helpers that create empty folders on disk.

use std::path::Path;
use std::{fs, io};

/// Makes `dir` and any parent folders that do not exist yet.
pub(crate) fn mkdir_p(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}
