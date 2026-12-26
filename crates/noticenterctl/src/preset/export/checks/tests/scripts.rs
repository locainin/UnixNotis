use super::{
    capture_file_overrides, restore_file_overrides, rewrite_host_specific_script_paths_in_sources,
};
use crate::preset::tests::make_source;
use crate::test_support::TempDirGuard;
use std::fs;

#[test]
fn script_rewrite_skips_non_utf8_files_instead_of_corrupting_them() {
    let root = TempDirGuard::new("binary");
    let binary = make_source(
        &root,
        "scripts/demo-widget",
        &[0xff, 0xfe, 0xfd, 0x00, b'/', b'h', b'o', b'm', b'e'],
    );
    let original_size = binary.size;
    let mut files = vec![binary];

    let leaks = rewrite_host_specific_script_paths_in_sources(&root.path, &mut files)
        .expect("rewrite check");

    assert!(leaks.is_empty());
    assert!(files[0].contents_override.is_none());
    assert_eq!(files[0].size, original_size);
}

#[test]
fn script_rewrite_reports_all_matched_needles_for_one_file() {
    let root = TempDirGuard::new("multi-needle");
    let root_text = root.path.display().to_string();
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"{root_text}/assets/a.png\"\nprintf '%s\\n' \"file://{root_text}/assets/b.png\"\n"
    );
    let mut files = vec![make_source(&root, "scripts/demo-widget", script.as_bytes())];

    let leaks = rewrite_host_specific_script_paths_in_sources(&root.path, &mut files)
        .expect("rewrite check");

    assert_eq!(leaks.len(), 1);
    assert_eq!(leaks[0].needles.len(), 2);
    assert!(files[0]
        .contents_override
        .as_ref()
        .expect("override bytes")
        .windows(b"${XDG_CONFIG_HOME:-$HOME/.config}/unixnotis".len())
        .any(|window| window == b"${XDG_CONFIG_HOME:-$HOME/.config}/unixnotis"));
}

#[test]
fn restore_file_overrides_recovers_size_and_bytes_without_metadata() {
    let root = TempDirGuard::new("restore");
    let mut files = vec![make_source(
        &root,
        "scripts/demo-widget",
        b"#!/bin/sh\necho ok\n",
    )];
    let snapshots = capture_file_overrides(&files);

    files[0].size = 999;
    files[0].contents_override = Some(b"changed".to_vec());
    fs::remove_file(&files[0].source_path).expect("remove source file");

    restore_file_overrides(&mut files, &snapshots);

    assert_eq!(files[0].size, snapshots[0].size);
    assert_eq!(files[0].contents_override, snapshots[0].contents_override);
}
