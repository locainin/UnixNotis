use std::fs;

use super::*;

#[test]
fn unchanged_surface_keeps_its_watch_and_invalid_roots_retire_it() {
    let root = std::env::temp_dir().join(format!("unixnotis-switch-{}", std::process::id()));
    fs::create_dir_all(&root).expect("create theme root");
    let mut paths = unixnotis_core::Config::default().resolve_theme_paths_from(&root);
    let mut watch = super::CssWatch::new(CssKind::Popup, || {}, None);
    watch.update(&paths).expect("initial registration");
    let active = std::sync::Arc::downgrade(&watch.active.as_ref().expect("active watcher").retry);

    paths.panel_css = root.join("other/panel.css");
    watch.update(&paths).expect("ignore unrelated surface");
    assert!(active.upgrade().is_some());

    paths.popup_css = PathBuf::new();
    watch.update(&paths).expect_err("reject empty path");
    assert!(
        active.upgrade().is_none(),
        "the obsolete registration must be retired"
    );

    paths.popup_css = root.join("popup.css");
    watch.update(&paths).expect("retry previous paths");
    assert!(watch.active.is_some());
    drop(watch);
    fs::remove_dir_all(root).expect("remove watch roots");
}
