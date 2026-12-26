use anyhow::{anyhow, Result};
use std::io::{self, Read};
use std::path::Path;

pub(super) const MAX_PRESET_COMPRESSED_BYTES: u64 = 96 * 1024 * 1024;
pub(super) const MAX_PRESET_DECOMPRESSED_BYTES: u64 = 80 * 1024 * 1024;

pub(in crate::preset) const MAX_PRESET_PAYLOAD_FILES: usize = 512;
pub(super) const MAX_PRESET_MANIFEST_BYTES: u64 = 1_048_576;
pub(in crate::preset) const MAX_PRESET_FILE_BYTES: u64 = 16_777_216;
pub(in crate::preset) const MAX_PRESET_TOTAL_PAYLOAD_BYTES: u64 = 67_108_864;

pub(super) struct DecompressedBudget<R> {
    inner: R,
    consumed: u64,
    limit: u64,
}

impl<R> DecompressedBudget<R> {
    pub(super) const fn new(inner: R, limit: u64) -> Self {
        Self {
            inner,
            consumed: 0,
            limit,
        }
    }
}

impl<R: Read> Read for DecompressedBudget<R> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }

        let remaining = self.limit.saturating_sub(self.consumed);
        if remaining == 0 {
            // Probe one byte so an archive ending exactly at the limit can still reach EOF
            let mut probe = [0_u8; 1];
            return match self.inner.read(&mut probe)? {
                0 => Ok(0),
                _ => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "preset bundle exceeds the {} byte decompressed limit",
                        self.limit
                    ),
                )),
            };
        }

        // The wrapped decoder never receives a buffer larger than the remaining budget
        let allowed = usize::try_from(remaining)
            .unwrap_or(usize::MAX)
            .min(output.len());
        let read = self.inner.read(&mut output[..allowed])?;
        self.consumed = self
            .consumed
            .checked_add(u64::try_from(read).unwrap_or(u64::MAX))
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "archive byte overflow"))?;
        Ok(read)
    }
}

pub(super) fn validate_entry_size(
    kind: &str,
    path: &Path,
    declared_size: u64,
    max: u64,
) -> Result<()> {
    if declared_size <= max {
        return Ok(());
    }

    Err(anyhow!(
        "preset bundle {kind} entry is too large: {} ({} bytes, max {} bytes)",
        path.display(),
        declared_size,
        max
    ))
}

pub(super) fn checked_payload_total(current: u64, next: u64) -> Result<u64> {
    let total = current
        .checked_add(next)
        .ok_or_else(|| anyhow!("preset bundle payload size overflow"))?;
    if total > MAX_PRESET_TOTAL_PAYLOAD_BYTES {
        return Err(anyhow!(
            "preset bundle payload is too large: {total} bytes, max {MAX_PRESET_TOTAL_PAYLOAD_BYTES} bytes"
        ));
    }

    Ok(total)
}
