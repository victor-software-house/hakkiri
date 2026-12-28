//! The options of a run, which only the project's config sets.

use ctl_core::input::{FieldPath, Input};

use super::{Faults, Raw, key_line_of};
use crate::cli::{FailLevel, OnUnknown, Reaction};

/// The options as the project's config sets them.
/// A flag and its variable win over each.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RunOptions {
    pub(crate) fail_level: Option<FailLevel>,
    pub(crate) gitignore: Option<bool>,
    pub(crate) generated: Option<bool>,
    pub(crate) on_unmatched: Option<Reaction>,
    pub(crate) on_unknown: Option<OnUnknown>,
    pub(crate) on_unused_ignore: Option<Reaction>,
    pub(crate) on_missing_reason: Option<Reaction>,
}

/// Refuses each key of a package's settings file `raw` that belongs to the
/// project's config, on the line of the key.
pub(super) fn refuse_in_package(raw: &Raw, input: &Input, faults: &mut Faults<'_>) {
    let options = &raw.options;
    for (key, set) in [
        ("fail_level", options.fail_level.is_some()),
        ("gitignore", options.gitignore.is_some()),
        ("generated", options.generated.is_some()),
        ("on_unmatched", options.on_unmatched.is_some()),
        ("on_unknown", options.on_unknown.is_some()),
        ("ignore", raw.ignore.is_some()),
        ("on_unused_ignore", options.on_unused_ignore.is_some()),
        ("on_missing_reason", options.on_missing_reason.is_some()),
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
