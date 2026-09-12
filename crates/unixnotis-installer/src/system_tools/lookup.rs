//! Production validation for installer-owned external tools

use std::path::PathBuf;

pub(super) fn trusted_program_path(program: &str) -> Option<PathBuf> {
    // Core owns bare-name validation, file checks, and trusted-directory policy
    unixnotis_core::util::trusted_system_program_path(program)
}
