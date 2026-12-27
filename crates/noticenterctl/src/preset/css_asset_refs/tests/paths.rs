use std::path::Path;

use super::{asset_path_reason, has_css_extension};

#[test]
fn css_path_helpers_accept_css_extensions_case_insensitively() {
    assert!(has_css_extension(Path::new("PANEL.CSS")));
    assert!(!has_css_extension(Path::new("panel.toml")));
}

#[test]
fn asset_path_reason_rejects_only_lexical_root_escapes() {
    let root = Path::new("/config/unixnotis");

    assert_eq!(
        asset_path_reason(root, &root.join("assets/image.png")),
        None
    );
    assert!(asset_path_reason(root, Path::new("/config/outside.png")).is_some());
}
