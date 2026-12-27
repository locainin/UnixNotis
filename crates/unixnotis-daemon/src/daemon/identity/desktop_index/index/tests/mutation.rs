//! Executable lookup-index mutation cases

use std::collections::HashSet;

use super::super::super::model::{DesktopIdentityIndex, DesktopRecord, LaunchSpec};
use crate::daemon::identity::desktop_index::provenance::InstallProvenance;
use crate::daemon::identity::executable::FileIdentity;

#[test]
fn executable_evidence_waits_for_final_runtime_binding() {
    let old = identity(70);
    let new = identity(71);
    let mut index = DesktopIdentityIndex::default();
    index.index_desktop_record(record(old));
    // Package validation can still replace the candidate with the direct launcher
    assert!(index.records_for_executable(old).is_empty());
    assert!(index.family_for_record(&index.records[0]).is_none());
    index.records[0].runtime_executable_identity = Some(new);
    index.records[0]
        .launch_spec
        .as_mut()
        .expect("runtime launch specification")
        .runtime_executable = new;

    index.build_runtime_indexes();

    assert!(index.records_for_executable(old).is_empty());
    assert_eq!(index.records_for_executable(new).len(), 1);
}

#[test]
fn protected_brand_lookup_uses_the_indexed_normalized_record() {
    let mut index = DesktopIdentityIndex::default();
    let mut record = record(identity(72));
    record.system_origin = true;
    record.display_name = "Example Brand".to_string();
    record.id = "org.example.Brand".to_string();
    index.index_desktop_record(record);

    let matched = index.records_for_claim("Example Brand");

    assert_eq!(matched.len(), 1);
    assert_eq!(matched[0].id, "org.example.Brand");
    assert!(index.system_brand_records.values().all(|indices| {
        indices
            .iter()
            .all(|record_index| *record_index < index.records.len())
    }));
}

#[test]
fn families_preserve_file_identity_and_unknown_provenance_boundaries() {
    let common = identity(91);
    let mut first = record(common);
    first.runtime_executable_provenance = InstallProvenance::ImmutableBundle {
        bundle_id: "example".into(),
    };
    let mut alias = first.clone();
    alias.id = "org.example.App.Tools".into();
    let mut other = first.clone();
    other.runtime_executable_identity = Some(FileIdentity {
        device: 2,
        ..common
    });
    let mut system = first.clone();
    system.system_origin = true;
    let mut index = DesktopIdentityIndex::default();
    for item in [first, other, record(common), alias, record(common), system] {
        index.index_desktop_record(item);
    }
    index.build_runtime_indexes();

    let records = &index.records;
    assert!(index.records_share_family(&records[0], &records[3]));
    assert!(!index.records_share_family(&records[0], &records[1]));
    assert!(!index.records_share_family(&records[2], &records[4]));
    assert!(!index.records_form_one_application_family(common, false));
    assert!(index.records_form_one_application_family(common, true));
    assert!(!index.records_form_one_application_family(identity(92), false));
    assert_eq!(
        index.canonical_id_for_record(&records[3]),
        "org.example.App"
    );
}

fn record(runtime: FileIdentity) -> DesktopRecord {
    DesktopRecord {
        id: "org.example.App".to_string(),
        display_name: "Example App".to_string(),
        badge_icon: "example-app".to_string(),
        desktop_path: None,
        declared_executable_path: Some("/usr/bin/example-app".into()),
        declared_executable_identity: Some(runtime),
        runtime_executable_path: Some("/usr/bin/example-app".into()),
        runtime_executable_identity: Some(runtime),
        desktop_identity: None,
        desktop_provenance: InstallProvenance::Unknown,
        declared_executable_provenance: InstallProvenance::Unknown,
        runtime_executable_provenance: InstallProvenance::Unknown,
        system_origin: false,
        system_association: false,
        association_eligible: true,
        launch_spec: Some(LaunchSpec {
            declared_executable: runtime,
            runtime_executable: runtime,
            arguments: Vec::new(),
            environment: Vec::new(),
            wrappers: Vec::new(),
            package_launcher: None,
            literal_files_are_system_managed: false,
        }),
        names: HashSet::new(),
    }
}

fn identity(inode: u64) -> FileIdentity {
    FileIdentity {
        device: 1,
        inode,
        uid: 1_000,
        mode: 0o100_755,
    }
}
