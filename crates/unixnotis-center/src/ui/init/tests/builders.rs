use std::fs;

use super::builders::icon_resolver_for_widgets;

#[test]
fn widget_icon_resolver_anchors_assets_to_active_config_directory() {
    let directory = tempfile::tempdir().expect("asset fixture");
    let root = directory.path();
    let asset_dir = root.join("assets");
    let asset = asset_dir.join("status.png");
    fs::create_dir_all(&asset_dir).expect("create asset directory");
    fs::write(&asset, [0_u8]).expect("write regular asset fixture");

    let resolver = icon_resolver_for_widgets(&root.join("config.toml"));
    let resolved_path = resolver
        .resolve_icon_asset_path("assets/status.png")
        .expect("asset should resolve below config directory");

    assert_eq!(resolved_path, asset);
}
