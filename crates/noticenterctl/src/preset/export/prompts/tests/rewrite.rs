use super::{
    rewrite_host_specific_css_asset_refs_if_requested,
    rewrite_host_specific_script_paths_if_requested,
};
use crate::preset::config_root::CollectedConfigFiles;
use crate::preset::tests::make_source;
use crate::test_support::TempDirGuard;
use anyhow::anyhow;
use std::fs;

#[test]
fn css_prompt_error_restores_staged_bytes_and_size() {
    let root = TempDirGuard::new("css-restore");
    let asset_path = root.path.join("assets/example.png");
    fs::create_dir_all(asset_path.parent().expect("asset parent")).expect("create asset dir");
    fs::write(&asset_path, b"png").expect("write asset");
    let original = format!(
        ".panel {{ background-image: url(\"file://{}\"); }}\n",
        asset_path.display()
    );
    let file = make_source(&root, "base.css", original.as_bytes());
    let original_size = file.size;
    let mut collected = CollectedConfigFiles {
        files: vec![file],
        ..CollectedConfigFiles::default()
    };

    let error =
        rewrite_host_specific_css_asset_refs_if_requested(&root.path, &mut collected, |_leaks| {
            Err(anyhow!("prompt failed"))
        })
        .expect_err("prompt should fail");

    assert!(error.to_string().contains("prompt failed"));
    assert!(collected.files[0].contents_override.is_none());
    assert_eq!(collected.files[0].size, original_size);
}

#[test]
fn script_prompt_error_restores_staged_bytes_and_size() {
    let root = TempDirGuard::new("script-restore");
    let original = format!(
        "#!/bin/sh\necho \"{}/assets/example.png\"\n",
        root.path.display()
    );
    let file = make_source(&root, "scripts/demo-widget", original.as_bytes());
    let original_size = file.size;
    let mut collected = CollectedConfigFiles {
        files: vec![file],
        ..CollectedConfigFiles::default()
    };

    let error =
        rewrite_host_specific_script_paths_if_requested(&root.path, &mut collected, |_leaks| {
            Err(anyhow!("prompt failed"))
        })
        .expect_err("prompt should fail");

    assert!(error.to_string().contains("prompt failed"));
    assert!(collected.files[0].contents_override.is_none());
    assert_eq!(collected.files[0].size, original_size);
}
