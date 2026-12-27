mod entrypoints;
mod health;
mod journal;
mod manifest;
mod recovery;
mod transaction;

use std::path::Path;

use anyhow::Result;

use super::transaction::install_release_generation_transaction;
use crate::paths::InstallPaths;

pub(in crate::actions) fn install_release_generation(
    paths: &InstallPaths,
    release_source: &Path,
    binaries: &[String],
) -> Result<String> {
    let reservation =
        crate::actions::DaemonActivationReservation::test_guard(std::sync::Arc::default());
    install_release_generation_transaction(paths, release_source, binaries, &reservation, || Ok(()))
}
