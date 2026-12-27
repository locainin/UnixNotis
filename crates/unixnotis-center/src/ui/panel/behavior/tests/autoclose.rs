use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use gtk::prelude::*;

use crate::control::{UiCommand, UiEvent};

#[gtk::test]
fn reload_switches_blur_close_without_duplicating_handlers() {
    let (_dir, mut state) = crate::ui::test_state::state();
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    state.command_tx = tx;
    let mut config = state.config.clone();
    config.panel.close_on_click_outside = false;
    config.panel.close_on_blur = true;

    state.apply_reloaded_panel(&config);
    state.apply_reloaded_panel(&config);
    // A hidden panel must ignore the same focus notification
    state.panel.window.notify("is-active");
    assert!(rx.try_recv().is_err());

    state.panel_visible_flag.store(true, Ordering::SeqCst);
    state.panel.window.notify("is-active");
    assert!(matches!(rx.try_recv(), Ok(UiCommand::ClosePanel)));
    assert!(rx.try_recv().is_err());

    config.panel.close_on_blur = false;
    state.apply_reloaded_panel(&config);
    state.panel.window.notify("is-active");
    assert!(rx.try_recv().is_err());
}

#[gtk::test]
fn outside_watcher_supersedes_blur_and_stops_on_reload() {
    let (dir, mut state) = crate::ui::test_state::state();
    let (tx, mut commands) = tokio::sync::mpsc::channel(8);
    state.command_tx = tx;
    let (tx, events) = async_channel::bounded(8);
    state.event_tx = tx;
    state.panel_visible_flag.store(true, Ordering::SeqCst);
    let mut config = state.config.clone();
    config.panel.close_on_click_outside = false;
    config.panel.close_on_blur = true;
    state.apply_reloaded_panel(&config);

    // No session socket means click-away must fall back to the configured blur handler
    state.auto_close.socket_path = None;
    config.panel.close_on_click_outside = true;
    state.apply_reloaded_panel(&config);
    state.panel.window.notify("is-active");
    assert!(matches!(commands.try_recv(), Ok(UiCommand::ClosePanel)));

    let path = dir.path().join("events.sock");
    let listener = UnixListener::bind(&path).expect("test socket");
    listener.set_nonblocking(true).expect("nonblocking socket");
    state.auto_close.socket_path = Some(path);
    state.apply_reloaded_panel(&config);
    let mut socket = wait_for(|| listener.accept().ok().map(|(stream, _)| stream));
    socket.set_nonblocking(true).expect("nonblocking socket");
    state.apply_reloaded_panel(&config);
    state.panel.window.notify("is-active");
    assert!(commands.try_recv().is_err());

    // A second reload must keep the existing stream, including its pending read
    socket
        .write_all(b"workspace>>1\nactivewindowv2>>123\n")
        .expect("send compositor events");
    assert!(matches!(
        wait_for(|| events.try_recv().ok()),
        UiEvent::ClickOutside
    ));
    assert!(events.is_empty());
    assert!(listener.accept().is_err());

    config.panel.close_on_click_outside = false;
    state.apply_reloaded_panel(&config);
    // Stopping the watcher closes even an idle stream without waiting for another event
    assert_eq!(wait_for(|| socket.read(&mut [0]).ok()), 0);
    state.panel.window.notify("is-active");
    assert!(matches!(commands.try_recv(), Ok(UiCommand::ClosePanel)));

    // Re-enabling starts a fresh watcher whose lifetime is tied to the panel
    config.panel.close_on_click_outside = true;
    state.apply_reloaded_panel(&config);
    let mut reopened = wait_for(|| listener.accept().ok().map(|(stream, _)| stream));
    reopened.set_nonblocking(true).expect("nonblocking socket");
    drop(state);
    assert_eq!(wait_for(|| reopened.read(&mut [0]).ok()), 0);
}

fn wait_for<T>(mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for socket update"
        );
        glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
}
