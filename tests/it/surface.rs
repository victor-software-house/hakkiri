//! Full CLI surface snapshot suite (`--help`, `skill`, and `describe`) for
//! `hakkiri`.

use ctl_core::fixture::{SurfaceRunner, surface_snapshot_tests};
use hakkiri::cli::app;

surface_snapshot_tests! {
    app: app(),
    runner: SurfaceRunner::builder()
        .binary(env!("CARGO_BIN_EXE_hakkiri"))
        .redact_version(env!("CARGO_PKG_VERSION"))
        .build(),
}
