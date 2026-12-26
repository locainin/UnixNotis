use std::collections::HashMap;

use async_channel::Sender;
use tracing::debug;

use crate::control::UiEvent;

use crate::media::{mpris::is_plasma_browser_bridge, MediaInfo};

pub(super) async fn send_snapshot_if_changed(
    sender: &Sender<UiEvent>,
    cache: &HashMap<String, MediaInfo>,
    last_snapshot: &mut Vec<MediaInfo>,
) {
    // Snapshot keeps UI updates atomic and ordered
    let snapshot = build_snapshot(cache);
    if *last_snapshot == snapshot {
        // Identical snapshots do not need another UI event or list rebuild path
        return;
    }
    last_snapshot.clone_from(&snapshot);
    if let Err(err) = sender.send(UiEvent::MediaUpdated(snapshot)).await {
        // Lost snapshot sends leave the media view stale, so keep a debug breadcrumb here
        debug!(?err, "failed to send media updated snapshot");
    }
}

pub(super) fn build_snapshot(cache: &HashMap<String, MediaInfo>) -> Vec<MediaInfo> {
    // Snapshot building is the last step before UI fanout
    // Keep filtering, sort order, and dedupe rules together so one pass defines
    // exactly what the panel sees
    let mut infos: Vec<&MediaInfo> = cache
        .values()
        .filter(|info| is_active_player(info))
        .collect();
    // Cache sort keys to avoid repeated lowercasing in the comparator
    infos.sort_by_cached_key(|info| {
        (
            playback_rank(&info.playback_status),
            info.identity.to_lowercase(),
            info.bus_name.as_str(),
        )
    });
    // Each player has at most one key, so a better representative replaces
    // the card in its original slot without changing the group order
    let mut slots = HashMap::new();
    let mut selected: Vec<&MediaInfo> = Vec::with_capacity(infos.len());
    for info in infos {
        if let Some(key) = dedupe_key(info) {
            let index = *slots.entry(key).or_insert(selected.len());
            if let Some(current) = selected.get_mut(index) {
                if representative_precedes(info, current) {
                    *current = info;
                }
                continue;
            }
        }
        selected.push(info);
    }
    selected.into_iter().cloned().collect()
}

fn playback_rank(status: &str) -> u8 {
    u8::from(status != "Playing")
}

fn is_active_player(info: &MediaInfo) -> bool {
    // Playing and paused sessions remain visible to avoid disappearing on pause
    matches!(info.playback_status.as_str(), "Playing" | "Paused")
}

fn representative_precedes(candidate: &MediaInfo, current: &MediaInfo) -> bool {
    (media_score(candidate), &candidate.bus_name) < (media_score(current), &current.bus_name)
}

#[derive(Eq, Hash, PartialEq)]
enum PlayerKey {
    BrowserProcess(u32),
    BrowserTrack(String, String),
    PlayerTrack(String, String, String),
}

fn dedupe_key(info: &MediaInfo) -> Option<PlayerKey> {
    let browser = info.browser_family.is_some() || info.source_pid_hint.is_some();
    if browser {
        // Prefer the actual browser process even if track metadata is incomplete
        if let Some(pid) = browser_process_pid(info) {
            return Some(PlayerKey::BrowserProcess(pid));
        }
    }

    let title = normalize_token(&info.title);
    if title.is_empty() {
        return None;
    }
    let artist = normalize_token(&info.artist);
    if browser {
        // Generic titles alone cannot identify a track across browsers
        return (!artist.is_empty()).then_some(PlayerKey::BrowserTrack(title, artist));
    }
    Some(PlayerKey::PlayerTrack(
        normalize_token(&info.identity),
        title,
        artist,
    ))
}

fn browser_process_pid(info: &MediaInfo) -> Option<u32> {
    if let Some(source_pid) = info.source_pid_hint {
        // kde:pid identifies the browser that supplied the bridge metadata
        return Some(source_pid);
    }
    if is_plasma_browser_bridge(&info.bus_name) {
        // The authenticated owner is only the shared bridge helper
        return None;
    }
    info.owner_pid
}

fn media_score(info: &MediaInfo) -> (u8, u8) {
    // Duplicate groups keep the most useful card for the panel
    // Playing state matters first, then artwork breaks otherwise equal entries
    let status = playback_rank(&info.playback_status);
    let art_rank = u8::from(info.art_source.is_none());
    (status, art_rank)
}

pub(super) fn normalize_token(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_space = false;
    for ch in value.chars() {
        if ch.is_whitespace() {
            pending_space = !out.is_empty();
        } else if !ch.is_ascii_punctuation() && !ch.is_control() {
            // Keep non-Latin scripts, combining marks and symbols distinct
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.extend(ch.to_lowercase());
        }
    }
    out
}
