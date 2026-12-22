//! The options of a run, which only the project's config sets.

use ctl_core::input::{FieldPath, Input};

use super::{Faults, Raw, key_line_of};
use crate::cli::{FailLevel, OnUnknown, Reaction};

/// The options as the project's config sets them.
/// A flag and its variable win over each.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunOptions {
    pub(crate) fail_level: Option<FailLevel>,
    pub(crate) gitignore: Option<bool>,
    pub(crate) generated: Option<bool>,
    pub(crate) on_unmatched: Option<Reaction>,
    pub(crate) on_unknown: Option<OnUnknown>,
    pub(crate) on_unused_ignore: Option<Reaction>,
    pub(crate) on_missing_reason: Option<Reaction>,
}

impl RunOptions {
    pub(super) const fn of(raw: &Raw) -> Self {
        Self {
            fail_level: raw.fail_level,
            gitignore: raw.gitignore,
            generated: raw.generated,
            on_unmatched: raw.on_unmatched,
            on_unknown: raw.on_unknown,
            on_unused_ignore: raw.on_unused_ignore,
            on_missing_reason: raw.on_missing_reason,
        }
    }
}

/// Refuses each key of a package's settings file `raw` that belongs to the
/// project's config, on the line of the key.
pub(super) fn refuse_in_package(raw: &Raw, input: &Input, faults: &mut Faults<'_>) {
    for (key, set) in [
        ("fail_level", raw.fail_level.is_some()),
        ("gitignore", raw.gitignore.is_some()),
        ("generated", raw.generated.is_some()),
        ("on_unmatched", raw.on_unmatched.is_some()),
        ("on_unknown", raw.on_unknown.is_some()),
        ("ignore", raw.ignore.is_some()),
        ("on_unused_ignore", raw.on_unused_ignore.is_some()),
        ("on_missing_reason", raw.on_missing_reason.is_some()),
    ] {
        if set {
            faults.add(
                key_line_of(input, &FieldPath::root().key(key)),
                key,
                "belongs to the project's config, not a package's settings".to_owned(),
            );
        }
    }
}
