use super::collect_existing_icon_assets;
use crate::test_support::TempDirGuard;

#[test]
fn icon_asset_collection_keeps_only_existing_config_relative_files() {
    let root = TempDirGuard::new("export-assets");
    root.write("assets/cpu.png", [0_u8]);
    root.write("assets/display.svg", [0_u8]);
    let config = r#"
            [widgets.volume]
            icon_asset = "assets/cpu.png"

            [[widgets.cards]]
            icon_asset = "  assets/display.svg  "

            [[widgets.cards]]
            icon_asset = "assets/cpu.png"

            [widgets.brightness]
            icon_asset = "assets/missing.png"
        "#;

    let found = collect_existing_icon_assets(config.as_bytes(), &root.path)
        .expect("collect configured icon assets");

    assert_eq!(
        found,
        vec![
            std::path::PathBuf::from("assets/cpu.png"),
            std::path::PathBuf::from("assets/display.svg")
        ]
    );
}
