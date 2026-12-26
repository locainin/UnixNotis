//! Hyprland IPC helpers for panel visibility and work area hints

use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use gio::prelude::*;
use serde_json::Value;
use tracing::{debug, warn};
use unixnotis_core::{util, Margins};

use crate::control::UiEvent;

pub(super) fn event_socket_path() -> Option<PathBuf> {
    let signature = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let runtime_dir = env::var("XDG_RUNTIME_DIR").ok()?;
    if signature.is_empty() || runtime_dir.is_empty() {
        return None;
    }
    Some(PathBuf::from(format!(
        "{runtime_dir}/hypr/{signature}/.socket2.sock"
    )))
}

pub(super) fn start_active_window_watcher(
    path: &Path,
    event_tx: async_channel::Sender<UiEvent>,
    panel_visible: Arc<AtomicBool>,
) -> glib::JoinHandle<()> {
    let address = gio::UnixSocketAddress::new(path);
    // GIO futures cancel pending connects and reads when the panel aborts this task
    glib::MainContext::default().spawn_local(async move {
        let warn_interval = Duration::from_secs(10);
        let mut last_warn = retry_start_time(Instant::now(), warn_interval);
        loop {
            let result = watch_active_windows(&address, &event_tx, &panel_visible).await;
            let now = Instant::now();
            if now.duration_since(last_warn) >= warn_interval {
                warn!(?result, "hyprland event stream ended, reconnecting in 1s");
                last_warn = now;
            } else {
                debug!(?result, "hyprland event stream ended, reconnecting in 1s");
            }
            // Retry after both connection failures and compositor restarts
            glib::timeout_future(Duration::from_secs(1)).await;
        }
    })
}

async fn watch_active_windows(
    address: &gio::UnixSocketAddress,
    event_tx: &async_channel::Sender<UiEvent>,
    panel_visible: &AtomicBool,
) -> Result<(), glib::Error> {
    let connection = gio::SocketClient::new().connect_future(address).await?;
    let reader = gio::DataInputStream::new(&connection.input_stream());
    while let Some(line) = reader.read_line_future(glib::Priority::DEFAULT).await? {
        // Both activewindow and activewindowv2 are hints, the UI still checks the pointer
        if line.starts_with(b"activewindow") && panel_visible.load(Ordering::SeqCst) {
            let _ = event_tx.try_send(UiEvent::ClickOutside);
        }
    }
    Ok(())
}

fn retry_start_time(now: Instant, interval: Duration) -> Instant {
    // Very large intervals cannot move before the platform clock origin
    now.checked_sub(interval).unwrap_or(now)
}

/// Query Hyprland reserved work area for a specific output
pub fn refresh_reserved_work_area(
    output: Option<String>,
    event_tx: async_channel::Sender<UiEvent>,
) {
    thread::spawn(move || {
        let reserved = reserved_work_area_sync(output.as_deref());
        let _ = event_tx.try_send(UiEvent::WorkAreaUpdated(reserved));
    });
}

// Shared helper to query Hyprland work area synchronously on demand
// This supports first-open sizing without waiting for an async refresh
pub(super) fn reserved_work_area_sync(output: Option<&str>) -> Option<Margins> {
    let response = match send_command("j/monitors") {
        Ok(response) => response,
        Err(err) => {
            warn!(?err, "failed to query hyprland monitors");
            return None;
        }
    };
    let value: Value = match serde_json::from_str(&response) {
        Ok(value) => value,
        Err(err) => {
            let snippet = util::log_snippet(&response);
            warn!(
                ?err,
                response = %snippet,
                response_len = response.len(),
                "failed to parse hyprland monitors JSON"
            );
            return None;
        }
    };
    let monitors = value.as_array()?;
    // Walk monitors until the matching output is found; fall back to first when no output is requested
    for monitor in monitors {
        if let Some(output_name) = output {
            if !monitor_matches_output(monitor, output_name) {
                continue;
            }
        }
        let Some(reserved) = monitor.get("reserved") else {
            continue;
        };
        return parse_reserved(reserved);
    }
    None
}

fn monitor_matches_output(monitor: &Value, output: &str) -> bool {
    let output = output.trim();
    if output.is_empty() {
        return false;
    }

    // Hyprland uses connector-style names in "name"; model/description are kept for compatibility
    value_matches_output(monitor.get("name").and_then(Value::as_str), output)
        || value_matches_output(monitor.get("model").and_then(Value::as_str), output)
        || value_matches_output(monitor.get("description").and_then(Value::as_str), output)
}

fn value_matches_output(candidate: Option<&str>, output: &str) -> bool {
    candidate
        .map(str::trim)
        .is_some_and(|value| value.eq_ignore_ascii_case(output))
}

fn parse_reserved(value: &Value) -> Option<Margins> {
    // Hyprland "reserved" can show up either as a 4-element array or (in some contexts/tools)
    // as an object with explicit keys. Support both to be robust across versions/tools
    if let Some(array) = value.as_array() {
        if array.len() == 4 {
            // Hyprland JSON monitor output emits reserved as [top, right, bottom, left]
            // Normalize into our internal Margins { top, right, bottom, left } ordering
            let top = array[0].as_i64()?.max(0) as i32;
            let right = array[1].as_i64()?.max(0) as i32;
            let bottom = array[2].as_i64()?.max(0) as i32;
            let left = array[3].as_i64()?.max(0) as i32;

            // Debug log helps validate order on real systems (especially multi-monitor)
            debug!(left, top, right, bottom, "hyprland reserved margins parsed");

            return Some(Margins {
                top,
                right,
                bottom,
                left,
            });
        }
    }

    if let Some(object) = value.as_object() {
        // Object form is unambiguous; just read the named edges
        // Using and_then(Value::as_i64) ensures type correctness; any mismatch returns None
        let top = object.get("top").and_then(Value::as_i64)?.max(0) as i32;
        let right = object.get("right").and_then(Value::as_i64)?.max(0) as i32;
        let bottom = object.get("bottom").and_then(Value::as_i64)?.max(0) as i32;
        let left = object.get("left").and_then(Value::as_i64)?.max(0) as i32;

        debug!(
            left,
            top, right, bottom, "hyprland reserved margins parsed from object"
        );

        return Some(Margins {
            top,
            right,
            bottom,
            left,
        });
    }

    // Unknown shape (not array/object) or missing/invalid fields
    None
}

fn send_command(command: &str) -> std::io::Result<String> {
    // Hyprland exposes its IPC socket via XDG_RUNTIME_DIR + HYPRLAND_INSTANCE_SIGNATURE
    // If these env vars aren't present, we're not in a Hyprland session (or IPC isn't available)
    let signature = env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default();
    let runtime_dir = env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if signature.is_empty() || runtime_dir.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Hyprland environment not available",
        ));
    }

    // ".socket.sock" is Hyprland's request/response command socket (not the event stream)
    let socket_path = format!("{runtime_dir}/hypr/{signature}/.socket.sock");
    let mut stream = UnixStream::connect(&socket_path)?;

    // Hyprland expects newline-terminated commands on this socket
    let request = format!("{command}\n");
    stream.write_all(request.as_bytes())?;
    stream.flush()?; // Make sure the command is sent immediately.

    // Hyprland replies with a plain-text response; read it fully until EOF
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}

#[cfg(test)]
#[path = "tests/hyprland.rs"]
mod tests;
