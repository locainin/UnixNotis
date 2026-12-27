//! Production validation for daemon-owned external tools

use std::path::PathBuf;

pub(super) fn trusted_program_path(program: &str) -> Option<PathBuf> {
    // Core owns bare-name validation and the fixed trusted-directory policy
    unixnotis_core::util::trusted_system_program_path(program)
}
