use std::cell::RefCell;
use std::time::Duration;

use unixnotis_core::CommandSpec;

use super::{needs_polling, should_emit_watch_event, start_command_watch};

#[test]
fn pactl_watch_filters_to_sink_and_server() {
    let cmd = "pactl subscribe";
    assert!(should_emit_watch_event(cmd, "Event 'change' on sink #1"));
    assert!(should_emit_watch_event(cmd, "Event 'new' on server"));
    assert!(!should_emit_watch_event(cmd, "Event 'change' on source #2"));
    assert!(!should_emit_watch_event(
        cmd,
        "Event 'change' on sink-input #3"
    ));
}

#[test]
fn monitor_startup_noise_does_not_emit_watch_events() {
    assert!(!should_emit_watch_event(
        "nmcli -t monitor",
        "NetworkManager is running"
    ));
    assert!(!should_emit_watch_event(
        "udevadm monitor --udev --subsystem-match=rfkill",
        "monitor will print the received events for:"
    ));
    assert!(!should_emit_watch_event(
        "dbus-monitor --system type=signal,sender=org.bluez",
        "signal time=1 sender=org.freedesktop.DBus -> destination=:1.1 serial=1 path=/org/freedesktop/DBus; interface=org.freedesktop.DBus; member=NameAcquired\n   string \":1.1\""
    ));
}

#[test]
fn monitor_real_events_still_emit() {
    assert!(should_emit_watch_event(
        "nmcli -t monitor",
        "wlp0s20f3: connected"
    ));
    assert!(should_emit_watch_event(
        "udevadm monitor --udev --subsystem-match=rfkill",
        "UDEV  [1.0] change   /devices/platform/rfkill/rfkill0 (rfkill)"
    ));
    assert!(should_emit_watch_event(
        "dbus-monitor --system type=signal,sender=org.bluez",
        "signal time=1 sender=org.bluez path=/org/bluez; interface=org.freedesktop.DBus.Properties; member=PropertiesChanged"
    ));
    assert!(should_emit_watch_event(
        "dbus-monitor --system type=signal,sender=org.bluez",
        "signal time=1 sender=org.bluez path=/org/bluez; interface=org.bluez.Adapter1; member=NameLost"
    ));
    assert!(should_emit_watch_event(
        "dbus-monitor --system \"type=signal,interface=org.freedesktop.DBus\"",
        "signal time=2 sender=org.freedesktop.DBus path=/org/freedesktop/DBus; interface=org.freedesktop.DBus; member=NameLost\n   string \"org.example.Service\""
    ));
}

#[test]
fn custom_watch_commands_emit_non_empty_lines() {
    assert!(should_emit_watch_event("echo test", "anything"));
    assert!(!should_emit_watch_event("echo test", ""));
}

#[test]
fn custom_watch_commands_are_not_filtered_like_known_monitors() {
    // The startup-noise filters are intentionally tied to known monitor commands
    // Custom output can contain similar words and still be a real refresh event
    assert!(should_emit_watch_event(
        "echo dbus-monitor",
        "signal time=1 sender=org.freedesktop.DBus member=NameAcquired"
    ));

    // Wrapper commands stay visible unless a future parser can prove their target
    // This avoids dropping user-defined watcher output based on a name substring
    assert!(should_emit_watch_event(
        "my-nmcli-wrapper monitor",
        "NetworkManager is running"
    ));
}

#[gtk::test]
fn finite_watch_delivers_its_final_batch() {
    crate::test_support::configure_command_test_root();
    let (events, stopped) = async_channel::bounded(1);
    let (sender, receiver) = async_channel::unbounded();
    let watch = start_command_watch(
        &CommandSpec::direct("printf", ["first\nlast\n"]),
        &events,
        move || {
            sender.try_send(()).expect("receiver available");
        },
    )
    .expect("start watch");
    let context = gtk::glib::MainContext::default();
    context
        .block_on(async {
            gtk::glib::future_with_timeout(Duration::from_secs(2), receiver.recv()).await
        })
        .expect("callback deadline")
        .expect("missing final watch event");
    context
        .block_on(async {
            gtk::glib::future_with_timeout(Duration::from_secs(2), stopped.recv()).await
        })
        .expect("watcher should exit")
        .expect("exit signal");
    assert!(receiver.is_empty());
    let watch = RefCell::new(Some(watch));
    assert!(needs_polling(&watch));
    assert!(watch.borrow().is_none());
}
