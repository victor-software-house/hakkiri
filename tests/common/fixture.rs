//! Paths to test data for integration tests.

use std::path::{Path, PathBuf};

/// Joins `rel` onto the crate root.
pub(crate) fn path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}
