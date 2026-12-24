//! The `hakkiri` command: it parses the arguments, runs one verb, and prints
//! its result. ctl-core's `App` owns parsing, help, output, `describe`, and
//! `skill`.

mod config;
mod files;
mod formats;
mod package;
mod report;
mod run;
mod suite;
mod vocabulary;

use ctl_core::prelude::ExitCode;
use hakkiri::cli::{self, Command, app};
#[cfg(target_env = "musl")]
use mimalloc::MiMalloc;

use crate::report::Output;

/// musl's own allocator makes a parallel `check` about eight times slower, so
/// the musl build, the `linux-x64` release, allocates with mimalloc.
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() -> ExitCode {
    app().run(|cli| {
        Ok::<_, anyhow::Error>(match cli.command {
            Command::Check(args) => Output::Check(run::check(&args)),
            Command::Test(args) => Output::Test(suite::test(&args)),
        })
    })
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::app;

    #[test]
    fn skill_passes_contract() -> Result<(), Box<dyn Error>> {
        app().verify_skill()?;
        Ok(())
    }
}
