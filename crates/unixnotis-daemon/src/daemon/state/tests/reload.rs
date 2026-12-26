use std::fs;

use crate::test_support::{
    daemon_state_for_test, daemon_state_for_test_with_config, install_fake_canberra, notification,
    TempRoot,
};
use unixnotis_core::{Action, Config};

#[tokio::test]
async fn reload_keeps_live_actions_timers_and_dnd_across_invalid_edits() {
    let root = TempRoot::new("reload");
    let path = root.join("config.toml");
    let state = daemon_state_for_test(false).await;
    let mut row = notification("build");
    row.actions.push(Action {
        key: "open".into(),
        label: "Open".into(),
    });
    let (active, ticket) = {
        let mut store = state.store.lock().await;
        let active = store.insert(row, 0).active_notification();
        let ticket = store
            .set_expiration(&active, Some(std::time::Instant::now()))
            .expect("schedule active generation");
        let _ = store.set_dnd(true);
        (active, ticket)
    };

    fs::write(
        &path,
        "[[rules]]\nsummary = 'build'\nsilent = true\n[sound]\nenabled = false",
    )
    .expect("write config");
    state.reload_config(&path).await;
    fs::write(&path, "[[rules]]\napp_name = 'typo'").expect("write invalid rule");
    state.reload_config(&path).await;
    fs::remove_file(&path).expect("remove config");
    state.reload_config(&path).await;
    {
        let mut store = state.store.lock().await;
        assert!(store.dnd_enabled());
        assert!(store.is_active_notification_generation(active.id, &active));
        assert_eq!(
            store
                .active_notification_view(active.id)
                .expect("active row")
                .actions[0]
                .key,
            "open"
        );
        assert!(!active.suppress_sound);
        assert!(
            store
                .insert(notification("build"), 0)
                .active_notification()
                .suppress_sound
        );
        assert!(store.expire_if_current(ticket).is_some());
    }

    fs::write(&path, "[sound]\nenabled = false").expect("restore valid config");
    state.reload_config(&path).await;
    assert!(
        !state
            .store
            .lock()
            .await
            .insert(notification("build"), 0)
            .active_notification()
            .suppress_sound
    );
}

#[tokio::test(flavor = "current_thread")]
async fn reload_preserves_sound_cooldown_until_settings_change() {
    use crate::system_tools::routing::use_fake_tool_bin;

    let root = TempRoot::new("notification-flow-sound");
    install_fake_canberra(&root);
    let _tools = use_fake_tool_bin(root.path());
    let mut config = Config::default();
    config.sound.enabled = true;
    config.sound.default_name = Some("message-new".to_string());
    let state = daemon_state_for_test_with_config(config, false, None).await;
    let initial = state.sound.load_full();
    assert!(initial.play_from_hints(&notification("build").hints));
    let path = root.join("config.toml");
    fs::write(
        &path,
        "[panel]\nwidth = 420\n[sound]\nenabled = true\ndefault_name = 'message-new'",
    )
    .expect("write updated panel");
    state.reload_config(&path).await;
    // Unrelated edits must retain the backend and its playback cooldown
    assert!(std::sync::Arc::ptr_eq(&initial, &state.sound.load_full()));

    fs::write(&path, "[sound]\nenabled = false").expect("disable sound");
    state.reload_config(&path).await;
    assert!(!state.sound.load().has_playback_backend());
}
