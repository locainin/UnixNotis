//! Archive reads, writes, limits, and stored file metadata

mod budget;
mod preflight;
mod read;
#[cfg(test)]
mod tests;
mod write;

pub(super) use budget::{
    MAX_PRESET_FILE_BYTES, MAX_PRESET_PAYLOAD_FILES, MAX_PRESET_TOTAL_PAYLOAD_BYTES,
};
pub(super) use read::read_bundle;
pub(super) use write::write_bundle;

use super::manifest::PresetManifest;
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BundleFile {
    // Relative path inside the UnixNotis config root
    pub(super) relative_path: PathBuf,
    // Full file bytes captured from the bundle
    pub(super) contents: Vec<u8>,
    // Stored mode is restored on import so scripts keep execute bits
    pub(super) mode: u32,
}

#[derive(Debug)]
pub(super) struct BundleArchive {
    // The reader checks this manifest against the payload before returning
    pub(super) manifest: PresetManifest,
    // Payload files are kept separate from manifest metadata for simpler validation
    pub(super) files: Vec<BundleFile>,
}

fn sanitize_payload_mode(mode: u32, relative_path: &Path) -> Result<u32> {
    // Keep only permission bits and reject setuid/setgid/sticky flags from preset payloads
    if mode & 0o7000 != 0 {
        return Err(anyhow!(
            "preset payload contains unsupported special permission bits: {}",
            relative_path.display()
        ));
    }
    Ok(mode & 0o777)
}
