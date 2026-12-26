use super::super::files::{
    collect_css_files, display_config_root, format_display_path, Stylesheet,
};
use crate::test_support::TempDirGuard;
use std::path::{Path, PathBuf};
use unixnotis_core::MAX_CSS_FILE_BYTES;

#[test]
fn collect_css_files_recurses_skips_backup_dirs_and_sorts_results() {
    let temp = TempDirGuard::new("collect");
    temp.write("theme/b.css", "");
    temp.write("theme/nested/a.CSS", "");
    temp.write("theme/nested/readme.txt", "");
    temp.write("Backup-2026-01-01/ignored.css", "");

    let (canonical_root, files) = collect_css_files(temp.path()).expect("collect css files");
    let names = files
        .iter()
        .map(|path| {
            path.strip_prefix(&canonical_root)
                .expect("relative path")
                .display()
                .to_string()
        })
        .collect::<Vec<_>>();

    assert_eq!(names, vec!["theme/b.css", "theme/nested/a.CSS"]);
}

#[test]
fn collect_css_files_rejects_missing_root_with_context() {
    let temp = TempDirGuard::new("missing");
    let missing = temp.path().join("missing");

    let error = collect_css_files(&missing).expect_err("missing root should fail");

    assert!(error.to_string().contains("resolve config directory"));
}

#[test]
fn format_display_path_uses_config_root_for_nested_files_only() {
    let config_dir = PathBuf::from("/tmp/unixnotis-test-config");
    let display_root = "$TEST_CONFIG/unixnotis";

    assert_eq!(
        format_display_path(
            &config_dir,
            display_root,
            &config_dir.join("style/main.css")
        ),
        "$TEST_CONFIG/unixnotis/style/main.css"
    );
    assert_eq!(
        format_display_path(&config_dir, display_root, &config_dir),
        "$TEST_CONFIG/unixnotis"
    );
    assert_eq!(
        format_display_path(
            &config_dir,
            display_root,
            Path::new("/tmp/other/style/main.css")
        ),
        "/tmp/other/style/main.css"
    );
}

#[test]
fn display_config_root_falls_back_to_literal_path_for_nonstandard_roots() {
    let root = PathBuf::from("/tmp/unixnotis-nonstandard-root");

    assert_eq!(
        display_config_root(&root),
        "/tmp/unixnotis-nonstandard-root"
    );
}

#[test]
fn bounded_css_reader_accepts_the_exact_file_size_limit() {
    let root = TempDirGuard::new("exact-css");
    let path = root.write(
        "base.css",
        vec![b' '; usize::try_from(MAX_CSS_FILE_BYTES).expect("limit fits usize")],
    );
    let sheet = Stylesheet::read(&path).expect("exact-size CSS must be valid");
    assert_eq!(sheet.text.len() as u64, MAX_CSS_FILE_BYTES);
    assert_eq!(sheet.metadata.len(), MAX_CSS_FILE_BYTES);
}
