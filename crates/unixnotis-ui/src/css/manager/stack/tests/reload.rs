use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use gtk::gdk;
use unixnotis_core::{ThemeConfig, ThemePaths};

use super::super::model::{CssManager, CssManagerInner};
use crate::css::manager::layers::CssProviderLayer;
use crate::css::manager::provider::CssProviderBackend;
use crate::css::subscription::CssWatch;
use crate::css::CssKind;
use crate::css::CssLayerSource;

#[derive(Clone)]
struct RecordingProvider {
    label: &'static str,
    loaded: Rc<RefCell<Vec<(&'static str, String)>>>,
}

impl RecordingProvider {
    fn new(label: &'static str, loaded: Rc<RefCell<Vec<(&'static str, String)>>>) -> Self {
        Self { label, loaded }
    }
}

impl CssProviderBackend for RecordingProvider {
    fn load_css_data(&self, data: &str) {
        // Store the final CSS bytes after defaults, overrides, and URL rebasing are applied
        self.loaded
            .borrow_mut()
            .push((self.label, data.to_string()));
    }

    fn add_to_display(&self, _display: &gdk::Display, _priority: u32) {}
}

fn unique_theme_root(label: &str) -> PathBuf {
    static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

    // Process-local uniqueness is enough because these tests clean up their own directories
    let unique = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "unixnotis-ui-css-manager-{pid}-{label}-{unique}",
        pid = std::process::id(),
    ));
    fs::create_dir_all(&root).expect("create css manager test root");
    root
}

fn theme_paths(root: &Path) -> ThemePaths {
    ThemePaths {
        base_dir: root.to_path_buf(),
        base_css: root.join("base.css"),
        popup_css: root.join("popup.css"),
        panel_css: root.join("panel.css"),
        widgets_css: root.join("widgets.css"),
        media_css: root.join("media.css"),
    }
}

fn write_theme(paths: &ThemePaths, marker: &str) {
    fs::write(&paths.base_css, format!(".base {{ color: {marker}; }}")).expect("base css");
    fs::write(&paths.panel_css, format!(".panel {{ color: {marker}; }}")).expect("panel css");
    fs::write(
        &paths.widgets_css,
        format!(".widgets {{ color: {marker}; }}"),
    )
    .expect("widgets css");
    fs::write(&paths.media_css, format!(".media {{ color: {marker}; }}")).expect("media css");
    fs::write(&paths.popup_css, format!(".popup {{ color: {marker}; }}")).expect("popup css");
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the helper transfers the complete path bundle into the manager fixture"
)]
fn panel_manager(
    paths: ThemePaths,
    loaded: Rc<RefCell<Vec<(&'static str, String)>>>,
) -> CssManagerInner<RecordingProvider> {
    let theme_config = ThemeConfig::default();
    CssManagerInner {
        theme_paths: paths,
        theme_config,
        internal_structure: RecordingProvider::new("internal", Rc::clone(&loaded)),
        base: RecordingProvider::new("base", Rc::clone(&loaded)),
        panel: Some(RecordingProvider::new("panel", Rc::clone(&loaded))),
        widgets: Some(RecordingProvider::new("widgets", Rc::clone(&loaded))),
        media: Some(RecordingProvider::new("media", Rc::clone(&loaded))),
        motion_policy: Some(RecordingProvider::new("motion", Rc::clone(&loaded))),
        popup: None,
    }
}

fn popup_manager(
    paths: ThemePaths,
    loaded: Rc<RefCell<Vec<(&'static str, String)>>>,
) -> CssManagerInner<RecordingProvider> {
    CssManagerInner {
        theme_paths: paths,
        theme_config: ThemeConfig::default(),
        internal_structure: RecordingProvider::new("internal", Rc::clone(&loaded)),
        base: RecordingProvider::new("base", Rc::clone(&loaded)),
        panel: None,
        widgets: None,
        media: None,
        motion_policy: None,
        popup: Some(RecordingProvider::new("popup", loaded)),
    }
}

#[test]
fn configured_css_loads_without_a_theme_manifest() {
    let root = unique_theme_root("without-manifest");
    let paths = theme_paths(&root);
    let loaded = Rc::new(RefCell::new(Vec::new()));
    write_theme(&paths, "magenta");
    let manager = panel_manager(paths, Rc::clone(&loaded));

    let report = manager.reload(".fallback { color: red; }");

    assert!(report
        .layers
        .iter()
        .all(|layer| layer.source == CssLayerSource::Custom));
    assert!(loaded
        .borrow()
        .iter()
        .filter(|(label, _)| matches!(*label, "base" | "panel" | "widgets" | "media"))
        .all(|(_label, css)| css.contains("magenta")));
    fs::remove_dir_all(root).expect("remove css manager test root");
}

#[test]
fn panel_reload_loads_base_panel_widgets_and_media_layers() {
    let root = unique_theme_root("reload-panel");
    let paths = theme_paths(&root);
    let loaded = Rc::new(RefCell::new(Vec::new()));
    write_theme(&paths, "green");
    let manager = panel_manager(paths, Rc::clone(&loaded));

    let report = manager.reload(".fallback { color: red; }");

    assert_eq!(
        report
            .layers
            .iter()
            .map(|layer| layer.layer)
            .collect::<Vec<_>>(),
        vec![
            CssProviderLayer::Base,
            CssProviderLayer::Panel,
            CssProviderLayer::Widgets,
            CssProviderLayer::Media,
        ]
    );
    let loaded = loaded.borrow();
    let labels = loaded.iter().map(|(label, _)| *label).collect::<Vec<_>>();
    assert_eq!(
        labels,
        vec!["internal", "base", "panel", "widgets", "media", "motion"]
    );
    assert!(loaded
        .iter()
        .filter(|(label, _)| matches!(*label, "base" | "panel" | "widgets" | "media"))
        .all(|(_, css)| css.contains("green")));
    assert!(loaded
        .iter()
        .find(|(label, _)| *label == "internal")
        .is_some_and(|(_, css)| css.contains(".unixnotis-reload-notice")));
    assert!(loaded
        .iter()
        .find(|(label, _)| *label == "motion")
        .is_some_and(|(_, css)| css.contains(".unixnotis-reduced-motion")));

    fs::remove_dir_all(root).expect("remove css manager test root");
}

#[test]
fn update_theme_changes_the_paths_used_by_the_next_reload() {
    let old_root = unique_theme_root("old-theme");
    let new_root = unique_theme_root("new-theme");
    let old_paths = theme_paths(&old_root);
    let new_paths = theme_paths(&new_root);
    let loaded = Rc::new(RefCell::new(Vec::new()));
    write_theme(&old_paths, "red");
    write_theme(&new_paths, "blue");
    let mut manager = panel_manager(old_paths, Rc::clone(&loaded));

    let theme = ThemeConfig::default();
    manager.update_theme(new_paths, theme);
    let report = manager.reload(".fallback { color: red; }");

    assert_eq!(report.layers.len(), 4);
    let loaded = loaded.borrow();
    assert!(loaded
        .iter()
        .filter(|(label, _)| matches!(*label, "base" | "panel" | "widgets" | "media"))
        .all(|(_, css)| css.contains("blue")));
    assert!(loaded
        .iter()
        .filter(|(label, _)| matches!(*label, "base" | "panel" | "widgets" | "media"))
        .all(|(_, css)| !css.contains("red")));

    fs::remove_dir_all(old_root).expect("remove old css manager test root");
    fs::remove_dir_all(new_root).expect("remove new css manager test root");
}

#[gtk::test]
fn public_manager_reload_and_theme_update_report_the_applied_stack() {
    let old_root = unique_theme_root("public-old-theme");
    let new_root = unique_theme_root("public-new-theme");
    let old_paths = theme_paths(&old_root);
    let new_paths = theme_paths(&new_root);
    write_theme(&old_paths, "red");
    write_theme(&new_paths, "blue");
    let theme = ThemeConfig::default();
    let mut manager = CssManager::new_panel(old_paths, theme.clone());

    assert!(manager.update_theme(new_paths.clone(), theme.clone()));
    assert!(!manager.update_theme(new_paths.clone(), theme.clone()));
    let mut changed = theme;
    changed.card_radius += 1;
    assert!(manager.update_theme(new_paths.clone(), changed));
    let report = manager.reload(".fallback { color: red; }");

    assert_eq!(report.layers.len(), 4);
    assert_eq!(manager.inner.theme_paths.base_css, new_paths.base_css);

    fs::remove_dir_all(old_root).expect("remove public old css manager test root");
    fs::remove_dir_all(new_root).expect("remove public new css manager test root");
}

#[test]
fn reload_report_distinguishes_empty_and_unreadable_theme_files() {
    let root = unique_theme_root("fallback-sources");
    let paths = theme_paths(&root);
    let loaded = Rc::new(RefCell::new(Vec::new()));
    write_theme(&paths, "green");
    fs::write(&paths.panel_css, "  \n").expect("empty panel css");
    fs::remove_file(&paths.media_css).expect("remove media css");
    let manager = panel_manager(paths, loaded);

    let report = manager.reload(".fallback { color: red; }");

    let panel = report
        .layers
        .iter()
        .find(|layer| layer.layer == CssProviderLayer::Panel)
        .expect("panel layer");
    assert_eq!(panel.source, CssLayerSource::EmptyFallback);
    assert!(panel.error.is_none());
    let media = report
        .layers
        .iter()
        .find(|layer| layer.layer == CssProviderLayer::Media)
        .expect("media layer");
    assert_eq!(media.source, CssLayerSource::ReadFailureFallback);
    assert!(media.error.is_some());

    fs::remove_dir_all(root).expect("remove css fallback test root");
}

#[test]
fn popup_css_watcher_reloads_file_changes_without_a_manifest() {
    let root = unique_theme_root("watcher");
    let paths = theme_paths(&root);
    // The first load must use the configured file even though no theme manifest exists
    fs::write(&paths.popup_css, ".popup { color: red; }").expect("write first popup CSS");
    let loaded = Rc::new(RefCell::new(Vec::new()));
    let manager = popup_manager(paths.clone(), Rc::clone(&loaded));
    let initial = manager.reload(".fallback {}");
    assert_eq!(
        initial
            .layers
            .iter()
            .find(|layer| layer.layer == CssProviderLayer::Popup)
            .expect("popup layer")
            .source,
        CssLayerSource::Custom
    );
    assert!(loaded
        .borrow()
        .iter()
        .any(|(label, css)| *label == "popup" && css.contains("red")));

    let (reload_tx, reload_rx) = mpsc::channel();
    let mut watch = CssWatch::new(
        CssKind::Popup,
        move || {
            let _ = reload_tx.send(());
        },
        None,
    );
    watch.update(&paths).expect("start popup CSS watcher");
    // Atomic replacement mirrors a normal editor save and exercises the directory watcher
    let replacement = root.join("popup.css.tmp");
    fs::write(&replacement, ".popup { color: green; }").expect("write replacement popup CSS");
    fs::rename(&replacement, &paths.popup_css).expect("atomically replace popup CSS");
    reload_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("watcher should report the popup replacement");

    manager.reload(".fallback {}");
    assert!(loaded
        .borrow()
        .iter()
        .any(|(label, css)| *label == "popup" && css.contains("green")));
    fs::remove_dir_all(root).expect("remove css manager test directory");
}

#[gtk::test]
fn accepted_theme_changes_replace_live_watches_on_both_surfaces() {
    for kind in [CssKind::Panel, CssKind::Popup] {
        let old_dir = unique_theme_root("old-watch");
        let new_dir = unique_theme_root("new-watch");
        let old = theme_paths(&old_dir);
        let changed = theme_paths(&new_dir);
        let (mut manager, old_file, new_file) = match kind {
            CssKind::Panel => (
                CssManager::new_panel(old.clone(), ThemeConfig::default()),
                &old.widgets_css,
                changed.widgets_css.clone(),
            ),
            CssKind::Popup => (
                CssManager::new_popup(old.clone(), ThemeConfig::default()),
                &old.popup_css,
                changed.popup_css.clone(),
            ),
        };
        let (tx, rx) = async_channel::bounded(1);
        manager.watch_files(&old_dir.join("config.toml"), &tx, Ok, Err);
        drop(tx);
        let receive = |timeout| {
            gtk::glib::MainContext::default()
                .block_on(async { gtk::glib::future_with_timeout(timeout, rx.recv()).await })
        };

        // The default config shares a directory with the theme. Its own event reloads CSS
        fs::write(old_dir.join("config.toml"), "[widgets]").expect("save config");
        receive(Duration::from_secs(2))
            .expect("config update")
            .expect("open channel")
            .expect_err("a config edit must only emit the config event")
            .begin();
        assert!(
            receive(Duration::from_millis(400)).is_err(),
            "duplicate CSS event on config save"
        );

        let snapshot = manager.clone();
        manager.update_theme(changed, ThemeConfig::default());
        fs::write(&new_file, ".new {}").expect("edit new theme");
        receive(Duration::from_secs(2))
            .expect("reload new file")
            .expect("open channel")
            .expect("CSS change")
            .begin();
        fs::write(old_file, ".old {}").expect("edit previous theme");
        assert!(receive(Duration::from_millis(400)).is_err());
        fs::write(old_dir.join("config.toml"), "[panel]").expect("edit original config");
        receive(Duration::from_secs(2))
            .expect("config update")
            .expect("open channel")
            .expect_err("a config edit must only emit the config event")
            .begin();
        drop(snapshot);
        drop(manager);
        assert!(matches!(receive(Duration::from_secs(2)), Ok(Err(_))));
        fs::remove_dir_all(old_dir).expect("remove old directory");
        fs::remove_dir_all(new_dir).expect("remove new directory");
    }
}
