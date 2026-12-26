use anyhow::{anyhow, Context, Result};
use flate2::read::GzDecoder;
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use tar::Archive;

use super::super::manifest::{PresetManifest, PRESET_FORMAT_VERSION};
use super::super::pathing::{
    archive_payload_relative, format_relative_path, normalize_relative_path, MANIFEST_ARCHIVE_PATH,
};
use super::budget::{
    checked_payload_total, validate_entry_size, DecompressedBudget, MAX_PRESET_COMPRESSED_BYTES,
    MAX_PRESET_DECOMPRESSED_BYTES, MAX_PRESET_FILE_BYTES, MAX_PRESET_MANIFEST_BYTES,
    MAX_PRESET_PAYLOAD_FILES, MAX_PRESET_TOTAL_PAYLOAD_BYTES,
};
use super::preflight::preflight_archive;
use super::{sanitize_payload_mode, BundleArchive, BundleFile};

pub fn read_bundle(bundle_path: &Path) -> Result<BundleArchive> {
    read_bundle_with_limits(
        bundle_path,
        MAX_PRESET_COMPRESSED_BYTES,
        MAX_PRESET_DECOMPRESSED_BYTES,
    )
}

pub(super) fn read_bundle_with_limits(
    bundle_path: &Path,
    compressed_limit: u64,
    decompressed_limit: u64,
) -> Result<BundleArchive> {
    // Import and inspect use the same reader so validation stays consistent
    let mut input = File::open(bundle_path)
        .with_context(|| format!("open preset bundle {}", bundle_path.display()))?;
    let metadata = input
        .metadata()
        .with_context(|| format!("inspect preset bundle {}", bundle_path.display()))?;
    if !metadata.is_file() {
        return Err(anyhow!("preset bundle input must be a regular file"));
    }
    if metadata.len() > compressed_limit {
        return Err(anyhow!(
            "preset bundle is too large: {} compressed bytes, max {compressed_limit} bytes",
            metadata.len()
        ));
    }

    // Raw preflight exposes extension records that tar normally consumes internally
    preflight_archive(&mut input, decompressed_limit)?;

    // The decoder budget also covers extension records that tar consumes before yielding entries
    let decoder = GzDecoder::new(input);
    let bounded = DecompressedBudget::new(decoder, decompressed_limit);
    read_entries(Archive::new(bounded))
}

fn read_entries(mut archive: Archive<impl Read>) -> Result<BundleArchive> {
    let mut manifest_contents = None::<String>;
    let mut files = BTreeMap::<PathBuf, BundleFile>::new();

    let mut total_payload_bytes = 0u64;

    for entry in archive.entries().context("read preset bundle entries")? {
        let mut entry = entry.context("read preset bundle entry")?;
        let archive_path = entry.path().context("read bundle entry path")?.into_owned();
        // Entry::size includes PAX size overrides while Header::size only reads the raw header
        let declared_size = entry.size();
        if entry.header().entry_type().is_dir() {
            if declared_size != 0 {
                // Skipping a sized directory would still decompress its body while seeking ahead
                return Err(anyhow!(
                    "preset bundle directory entry has a nonzero size: {}",
                    archive_path.display()
                ));
            }
            // Ordinary zero-sized directory records do not contribute preset payloads
            continue;
        }

        if archive_path == Path::new(MANIFEST_ARCHIVE_PATH) {
            if manifest_contents.is_some() {
                return Err(anyhow!("preset bundle contains duplicate manifest.toml"));
            }
            validate_entry_size(
                "manifest",
                &archive_path,
                declared_size,
                MAX_PRESET_MANIFEST_BYTES,
            )?;
            // Manifest text is read as UTF-8 so later checks can reason about field values
            let mut contents = String::new();
            entry
                .read_to_string(&mut contents)
                .context("read preset manifest")?;
            manifest_contents = Some(contents);
            continue;
        }

        let Some(relative_path) = archive_payload_relative(&archive_path)? else {
            // Only payload entries are turned into bundle files
            continue;
        };
        if !entry.header().entry_type().is_file() {
            return Err(anyhow!(
                "preset bundle contains a non-file payload entry: {}",
                archive_path.display()
            ));
        }
        if files.len() >= MAX_PRESET_PAYLOAD_FILES {
            return Err(anyhow!(
                "preset bundle contains too many payload files: max {MAX_PRESET_PAYLOAD_FILES}"
            ));
        }
        validate_entry_size(
            "payload",
            &archive_path,
            declared_size,
            MAX_PRESET_FILE_BYTES,
        )?;
        total_payload_bytes = checked_payload_total(total_payload_bytes, declared_size)?;
        // Check duplicates before allocating or reading the payload
        let Entry::Vacant(slot) = files.entry(relative_path.clone()) else {
            return Err(anyhow!(
                "preset bundle contains duplicate payload entry: {}",
                format_relative_path(&relative_path)
            ));
        };

        let mut contents = Vec::new();
        entry
            .read_to_end(&mut contents)
            .with_context(|| format!("read bundle payload {}", archive_path.display()))?;
        let mode = sanitize_payload_mode(entry.header().mode().unwrap_or(0o644), &relative_path)?;

        slot.insert(BundleFile {
            relative_path,
            contents,
            mode,
        });
    }

    let manifest_contents =
        manifest_contents.ok_or_else(|| anyhow!("preset bundle is missing manifest.toml"))?;
    let manifest = validate_manifest(&manifest_contents, &files)?;
    Ok(BundleArchive {
        manifest,
        files: files.into_values().collect(),
    })
}

fn validate_manifest(
    manifest_contents: &str,
    files: &BTreeMap<PathBuf, BundleFile>,
) -> Result<PresetManifest> {
    let manifest = PresetManifest::decode(manifest_contents).context("decode preset manifest")?;
    if manifest.format_version != PRESET_FORMAT_VERSION {
        return Err(anyhow!(
            "unsupported preset format version {}",
            manifest.format_version
        ));
    }
    validate_manifest_budget(&manifest)?;

    let expected_paths = validated_manifest_paths(&manifest)?;
    // Both maps are sorted by normalized path, so compare sizes without copying paths
    let actual_paths = files
        .iter()
        .map(|(path, file)| (path, file.contents.len() as u64));
    if !actual_paths.eq(expected_paths.iter().map(|(path, size)| (path, *size))) {
        // Import trusts the manifest file list, so a mismatch means the bundle is corrupt
        let expected = expected_paths
            .keys()
            .map(|path| format_relative_path(path))
            .collect::<BTreeSet<_>>();
        let actual = files
            .keys()
            .map(|path| format_relative_path(path))
            .collect::<BTreeSet<_>>();
        return Err(anyhow!(
            "preset manifest file list does not match archive payload\nexpected: {expected:?}\nactual: {actual:?}"
        ));
    }

    Ok(manifest)
}

fn validated_manifest_paths(manifest: &PresetManifest) -> Result<BTreeMap<PathBuf, u64>> {
    let mut expected = BTreeMap::new();
    for file in &manifest.files {
        // Manifest paths follow the same relative-path contract as archive payload entries
        let path = normalize_relative_path(Path::new(&file.path))?;
        if expected.insert(path, file.size).is_some() {
            return Err(anyhow!(
                "preset manifest contains a duplicate file path: {}",
                file.path
            ));
        }
    }

    // Inspect summaries must describe the payload instead of trusting attacker-provided flags
    let has_assets = expected.keys().any(|path| path.starts_with("assets"));
    let has_scripts = expected.keys().any(|path| path.starts_with("scripts"));
    if manifest.has_assets != has_assets || manifest.has_scripts != has_scripts {
        return Err(anyhow!(
            "preset manifest asset or script summary does not match its file list"
        ));
    }

    Ok(expected)
}

fn validate_manifest_budget(manifest: &PresetManifest) -> Result<()> {
    if manifest.files.len() > MAX_PRESET_PAYLOAD_FILES {
        return Err(anyhow!(
            "preset manifest lists too many payload files: max {MAX_PRESET_PAYLOAD_FILES}"
        ));
    }

    let mut total = 0u64;
    for file in &manifest.files {
        if file.size > MAX_PRESET_FILE_BYTES {
            return Err(anyhow!(
                "preset manifest file is too large: {} ({} bytes, max {} bytes)",
                file.path,
                file.size,
                MAX_PRESET_FILE_BYTES
            ));
        }
        total = total
            .checked_add(file.size)
            .ok_or_else(|| anyhow!("preset manifest payload size overflow"))?;
    }

    if total > MAX_PRESET_TOTAL_PAYLOAD_BYTES {
        return Err(anyhow!(
            "preset manifest payload is too large: {total} bytes, max {MAX_PRESET_TOTAL_PAYLOAD_BYTES} bytes"
        ));
    }

    Ok(())
}
