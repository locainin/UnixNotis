use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use notify::event::{CreateKind, DataChange, ModifyKind, RemoveKind};
use notify::{Event, EventKind};
use unixnotis_core::ThemePaths;

use super::{start_config_watcher, WatchTargets};
use crate::css::subscription::CssWatch;
use crate::css::CssKind;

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
fn config_event_filter_matches_the_path_and_its_ancestors() {
    let mut targets = WatchTargets {
        files: std::collections::HashSet::from([PathBuf::from("/tmp/theme/config.toml")]),
        ..WatchTargets::default()
    };
    for (path, expected) in [
        ("/tmp/config.toml", false),
        ("/tmp/theme/panel.css", false),
        ("/tmp/theme", true),
        ("/tmp/theme/config.toml", true),
    ] {
        let event = Event::new(EventKind::Modify(ModifyKind::Any)).add_path(PathBuf::from(path));
        assert_eq!(targets.record_event(&event), expected, "{path}");
    }
}

#[test]
fn config_watcher_ignores_neighbor_then_reports_target_write() {
    let root = unique_root("config");
    let config_path = root.join("config.toml");
    let neighbor_path = root.join("panel.css");
    fs::write(&config_path, "title = 'old'").expect("seed config file");
    let (tx, rx) = mpsc::channel();

    let config_watch = start_config_watcher(&config_path, move || {
        let _ = tx.send(());
    })
    .expect("start config watcher");

    fs::write(&neighbor_path, "/* unrelated */").expect("write neighboring css file");
    assert!(rx.recv_timeout(Duration::from_millis(350)).is_err());
    fs::write(&config_path, "title = 'new'").expect("update config file");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("config watcher should report the target write");

    drop(config_watch);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
    fs::remove_dir_all(root).expect("remove config watcher test directory");
}

#[test]
fn css_events_follow_theme_files_and_ignore_neighboring_config_edits() {
    let root = unique_root("filter");
    let mut targets = WatchTargets {
        files: [
            "panel.css",
            "imported.css",
            "assets/icon.svg",
            "assets/icon.png",
        ]
        .map(|file| root.join(file))
        .into_iter()
        .collect(),
        ..WatchTargets::default()
    };

    let cases = [
        (
            "panel.css",
            EventKind::Modify(ModifyKind::Data(DataChange::Content)),
            true,
        ),
        ("imported.css", EventKind::Create(CreateKind::File), true),
        (
            "config.toml.tmp",
            EventKind::Create(CreateKind::File),
            false,
        ),
        ("other.css", EventKind::Create(CreateKind::File), false),
        (
            "assets/icon.svg",
            EventKind::Modify(ModifyKind::Data(DataChange::Content)),
            true,
        ),
        ("assets/icon.png", EventKind::Remove(RemoveKind::File), true),
        (
            "config.toml",
            EventKind::Modify(ModifyKind::Data(DataChange::Content)),
            false,
        ),
        (
            "panel.css",
            EventKind::Access(notify::event::AccessKind::Any),
            false,
        ),
    ];

    for (relative, kind, expected) in cases {
        let event = Event::new(kind).add_path(root.join(relative));
        assert_eq!(
            targets.record_event(&event),
            expected,
            "unexpected CSS event result for {relative}"
        );
    }

    fs::remove_dir_all(root).expect("remove CSS filter test directory");
}

#[test]
fn css_event_filter_accepts_both_ends_of_an_atomic_rename() {
    let root = unique_root("rename-filter");
    let paths = theme_paths(&root);
    let mut targets = WatchTargets {
        files: std::iter::once(paths.panel_css.clone()).collect(),
        ..WatchTargets::default()
    };
    let replacement = root.join("panel.css.tmp");
    let event = Event::new(EventKind::Modify(ModifyKind::Name(
        notify::event::RenameMode::Both,
    )))
    .add_path(replacement)
    .add_path(paths.panel_css);

    assert!(targets.record_event(&event));

    fs::remove_dir_all(root).expect("remove CSS rename test directory");
}

#[test]
fn config_event_filter_ignores_non_mutating_access_events() {
    let event = Event::new(notify::EventKind::Access(notify::event::AccessKind::Any))
        .add_path(PathBuf::from("/tmp/config.toml"));

    let mut targets = WatchTargets {
        files: std::collections::HashSet::from([PathBuf::from("/tmp/config.toml")]),
        ..WatchTargets::default()
    };
    assert!(!targets.record_event(&event));
}

#[test]
fn reload_debounce_has_a_hard_upper_bound_when_events_keep_arriving() {
    let (tx, rx) = mpsc::channel();
    let event =
        Event::new(EventKind::Modify(ModifyKind::Any)).add_path(PathBuf::from("/tmp/panel.css"));
    let sender = std::thread::spawn(move || {
        for _ in 0..80 {
            if tx
                .send(super::WatchMessage::File(Ok(event.clone())))
                .is_err()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });

    let mut is_relevant = |_: &Event| true;
    let completed = super::coalesce_relevant_events(
        &rx,
        &mut is_relevant,
        "test",
        Duration::from_millis(10),
        Duration::from_millis(40),
    );

    drop(rx);
    sender
        .join()
        .expect("event sender should stop after the receiver closes");
    assert!(
        completed,
        "the hard debounce cap should end a continuous burst"
    );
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

#[test]
fn stop_cancels_a_pending_reload() {
    let (tx, rx) = mpsc::channel();
    tx.send(super::WatchMessage::Stop).expect("request stop");
    assert!(!super::coalesce_relevant_events(
        &rx,
        &mut |_| true,
        "test",
        Duration::from_secs(1),
        Duration::from_secs(2),
    ));
}

#[test]
fn first_config_save_is_detected_when_the_directory_was_missing() {
    let root = unique_root("first-save");
    let parent = root.join("unixnotis");
    let path = parent.join("config.toml");
    let (tx, rx) = mpsc::channel();
    let _handle = start_config_watcher(&path, move || {
        let _ = tx.send(());
    })
    .expect("start with built-in defaults");
    fs::create_dir(&parent).expect("create config directory");
    assert_eq!(
        rx.recv_timeout(Duration::from_millis(350)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    fs::write(&path, "[panel]").expect("first save");
    rx.recv_timeout(Duration::from_secs(2))
        .expect("pick up first save");

    fs::remove_dir_all(&parent).expect("remove config directory");
    fs::create_dir(&parent).expect("replace config directory");
    fs::write(&path, "[widgets]").expect("save replacement config");
    rx.recv_timeout(Duration::from_secs(2))
        .expect("reload replacement config");
    fs::write(&path, "[media]").expect("edit replacement config");
    rx.recv_timeout(Duration::from_secs(2))
        .expect("follow replacement directory");
    fs::remove_dir_all(root).expect("remove fixture");
}
