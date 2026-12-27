use super::super::write::{validate_export_manifest_size, validate_export_payload_sizes};
use super::super::{read_bundle, write_bundle};
use crate::preset::config_root::{CollectedConfigFiles, PresetFileSource};
use crate::preset::manifest::{PresetManifest, PresetManifestFile};
use crate::preset::tests::make_source;
use crate::test_support::TempDirGuard;
use std::path::PathBuf;

#[test]
fn archive_round_trip_keeps_manifest_and_payload() {
    // Bundle reads should return the same file list that export wrote
    let root = TempDirGuard::new("roundtrip");
    let bundle_path = root.path.join("demo.unixnotis");
    let mut script = make_source(&root, "scripts/status", b"#!/bin/sh\n");
    script.mode = 0o755;
    let config = make_source(&root, "config.toml", b"demo = true");
    let collected = CollectedConfigFiles {
        files: vec![script, config],
        ..Default::default()
    };
    let manifest = PresetManifest::new(
        "demo".to_string(),
        "2026-04-11T12:00:00Z".to_string(),
        "0.1.0".to_string(),
        vec![
            PresetManifestFile {
                path: "scripts/status".to_string(),
                size: 10,
            },
            PresetManifestFile {
                path: "config.toml".to_string(),
                size: 11,
            },
        ],
    );

    write_bundle(&bundle_path, &manifest, &collected).expect("write bundle");
    let bundle = read_bundle(&bundle_path).expect("read bundle");

    assert_eq!(bundle.manifest.bundle_name, "demo");
    assert_eq!(bundle.files.len(), 2);
    assert_eq!(bundle.files[0].contents, b"demo = true");
    assert_eq!(
        bundle.files[1].relative_path,
        PathBuf::from("scripts/status")
    );
    assert_eq!(bundle.files[1].mode, 0o755);
    assert_eq!(bundle.files[1].contents, b"#!/bin/sh\n");
}

#[test]
fn archive_round_trip_uses_overridden_file_bytes() {
    let root = TempDirGuard::new("override");
    let bundle_path = root.path.join("demo.unixnotis");
    let mut config = make_source(&root, "config.toml", b"demo = true");
    config.contents_override = Some(b"demo = false\n".to_vec());
    let collected = CollectedConfigFiles {
        files: vec![config],
        ..Default::default()
    };
    let manifest = PresetManifest::new(
        "demo".to_string(),
        "2026-04-11T12:00:00Z".to_string(),
        "0.1.0".to_string(),
        vec![PresetManifestFile {
            path: "config.toml".to_string(),
            size: 13,
        }],
    );

    write_bundle(&bundle_path, &manifest, &collected).expect("write bundle");
    let bundle = read_bundle(&bundle_path).expect("read bundle");

    assert_eq!(bundle.files.len(), 1);
    assert_eq!(bundle.files[0].contents, b"demo = false\n");
}

#[test]
fn export_size_validation_uses_override_bytes() {
    let collected = CollectedConfigFiles {
        files: vec![PresetFileSource {
            relative_path: PathBuf::from("config.toml"),
            source_path: PathBuf::from("config.toml"),
            size: 1,
            mode: 0o644,
            source_contents: vec![b'a'],
            contents_override: Some(vec![b'x'; 16_777_217]),
        }],
        skipped_symlinks: Vec::new(),
        skipped_non_regular: Vec::new(),
    };

    let error = validate_export_payload_sizes(&collected)
        .expect_err("oversized override should be rejected");
    assert!(error.to_string().contains("exceeds 16777216 bytes"));
}

#[test]
fn export_manifest_size_accepts_limit_and_rejects_next_byte() {
    assert!(validate_export_manifest_size(1_048_576).is_ok());
    assert!(validate_export_manifest_size(1_048_577).is_err());
}
