use std::fs;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;
use std::time::Duration;

use super::*;

#[test]
fn unchanged_surface_keeps_its_watch_and_invalid_roots_retire_it() {
    let root = std::env::temp_dir().join(format!("unixnotis-switch-{}", std::process::id()));
    fs::create_dir_all(&root).expect("create theme root");
    let mut paths = unixnotis_core::Config::default().resolve_theme_paths_from(&root);
    let mut watch = super::CssWatch::new(CssKind::Popup, || {}, None);
    assert!(watch.update(&paths).expect("initial registration"));
    let active = std::sync::Arc::downgrade(&watch.active.as_ref().expect("active watcher").retry);

    paths.panel_css = root.join("other/panel.css");
    assert!(!watch.update(&paths).expect("ignore unrelated surface"));
    assert!(active.upgrade().is_some());

    paths.popup_css = PathBuf::new();
    watch.update(&paths).expect_err("reject empty path");
    assert!(
        active.upgrade().is_none(),
        "the obsolete registration must be retired"
    );

    paths.popup_css = root.join("popup.css");
    assert!(watch.update(&paths).expect("retry previous paths"));
    assert!(watch.active.is_some());
    drop(watch);
    fs::remove_dir_all(root).expect("remove watch roots");
}

fn unique_root(label: &str) -> PathBuf {
    static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);
    let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "unixnotis-css-watch-{label}-{}-{serial}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create watcher test directory");
    root
}

fn theme_paths(root: &std::path::Path) -> ThemePaths {
    ThemePaths {
        base_dir: root.to_path_buf(),
        base_css: root.join("base.css"),
        popup_css: root.join("popup.css"),
        panel_css: root.join("panel.css"),
        widgets_css: root.join("widgets.css"),
        media_css: root.join("media.css"),
    }
}

#[test]
fn css_watcher_reports_a_registered_theme_write() {
    let root = unique_root("css");
    let paths = theme_paths(&root);
    fs::write(&paths.panel_css, ".panel { color: red; }").expect("seed panel css file");
    let (tx, rx) = mpsc::channel();

    let mut watch = CssWatch::new(
        CssKind::Panel,
        move || {
            let _ = tx.send(());
        },
        None,
    );
    watch.update(&paths).expect("start css watcher");

    fs::write(&paths.panel_css, ".panel { color: blue; }").expect("update panel css file");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("css watcher should report the registered theme write");

    fs::remove_dir_all(root).expect("remove css watcher test directory");
}

#[test]
fn missing_stylesheet_directory_does_not_disable_other_layers() {
    let root = unique_root("missing-directory");
    let mut paths = theme_paths(&root);
    paths.widgets_css = root.join("optional/widgets.css");
    let (tx, rx) = mpsc::channel();
    let mut watch = CssWatch::new(
        CssKind::Panel,
        move || {
            let _ = tx.send(());
        },
        None,
    );
    watch.update(&paths).expect("watch available layers");

    fs::write(&paths.panel_css, ".panel {}").expect("save available layer");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("reload available layer");
    fs::create_dir(root.join("optional")).expect("create missing directory");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("register new directory");
    fs::write(&paths.widgets_css, ".widget {}").expect("save new layer");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("reload new layer");
    fs::remove_dir_all(root).expect("clean up watcher");
}

#[test]
fn watcher_tracks_nested_import_creation_and_replacement() {
    let root = unique_root("imports");
    let paths = theme_paths(&root);
    fs::create_dir_all(root.join("nested/parts")).expect("create partials");
    let imported = root.join("nested/parts/dark theme.css");
    fs::write(&paths.popup_css, "@import 'nested/common.css';").expect("write root");
    fs::write(
        root.join("nested/common.css"),
        "@import url(parts/dark%20theme.css);",
    )
    .expect("write import");
    let (tx, rx) = mpsc::channel();
    let mut watch = CssWatch::new(
        CssKind::Popup,
        move || {
            let _ = tx.send(());
        },
        None,
    );
    watch.update(&paths).expect("watch imported stylesheets");

    fs::write(&imported, ".label { color: red; }").expect("create missing import");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("reload new import");
    fs::write(&paths.popup_css, "@import 'nested/replacement.css';").expect("change import");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("reload root");
    fs::write(&imported, ".label { color: blue; }").expect("save obsolete import");
    fs::write(root.join("nested/common.css"), ".old {}").expect("edit removed sibling");
    assert_eq!(
        rx.recv_timeout(Duration::from_millis(400)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    fs::write(root.join("nested/replacement.css"), ".label {}").expect("save replacement");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("reload replacement");
    fs::remove_dir_all(root).expect("clean up watcher");
}

#[test]
fn watcher_rebinds_after_directory_replacement() {
    let root = unique_root("directory-replacement");
    let paths = theme_paths(&root);
    let parts = root.join("parts");
    fs::create_dir(&parts).expect("create old directory");
    fs::write(&paths.popup_css, "@import 'parts/colors.css';").expect("write root");
    let (tx, rx) = mpsc::channel();
    let mut watch = CssWatch::new(
        CssKind::Popup,
        move || {
            let _ = tx.send(());
        },
        None,
    );
    watch.update(&paths).expect("watch partials");

    // A theme update can replace the directory before the debounce window closes
    fs::remove_dir(&parts).expect("remove old directory");
    fs::create_dir(&parts).expect("create replacement directory");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("reload after directory replacement");
    fs::write(parts.join("colors.css"), ".popup {}").expect("save partial");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("watch the replacement directory");
    fs::remove_dir_all(root).expect("clean up watcher");
}
