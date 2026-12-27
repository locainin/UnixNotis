use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use notify::event::{CreateKind, DataChange, ModifyKind, RemoveKind};
use notify::{Event, EventKind};

use super::{start_config_watcher, WatchTargets};

fn unique_root(label: &str) -> PathBuf {
    let root = crate::test_support::unique_temp_path(label);
    fs::create_dir_all(&root).expect("create watcher test directory");
    root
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
    let panel = root.join("panel.css");
    let mut targets = WatchTargets {
        files: std::iter::once(panel.clone()).collect(),
        ..WatchTargets::default()
    };
    let replacement = root.join("panel.css.tmp");
    let event = Event::new(EventKind::Modify(ModifyKind::Name(
        notify::event::RenameMode::Both,
    )))
    .add_path(replacement)
    .add_path(panel);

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

#[test]
fn config_watcher_follows_linked_config_after_atomic_save() {
    let root = unique_root("linked");
    let target = root.join("dotfiles/config.toml");
    fs::create_dir(target.parent().expect("target directory")).expect("create dotfiles directory");
    fs::write(&target, "").expect("write initial config");
    let link = root.join("config.toml");
    std::os::unix::fs::symlink(&target, &link).expect("link config");
    let (tx, rx) = mpsc::channel();
    let _watch = start_config_watcher(&link, move || {
        let _ = tx.send(());
    })
    .expect("watch symlink");

    let temp = target.with_extension("tmp");
    fs::write(&temp, "[panel]").expect("write replacement");
    fs::rename(&temp, &target).expect("save over target");
    let result = rx.recv_timeout(Duration::from_secs(3));
    fs::remove_dir_all(root).expect("clean up");
    result.expect("an editor replaced the linked file");
}
