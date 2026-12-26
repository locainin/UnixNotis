use crate::media::MediaInfo;

use super::MediaSelection;

fn media_info(bus_name: &str, title: &str) -> MediaInfo {
    MediaInfo {
        bus_name: bus_name.to_string(),
        identity: bus_name.to_string(),
        browser_family: None,
        owner_pid: None,
        source_pid_hint: None,
        title: title.to_string(),
        artist: String::new(),
        playback_status: "Paused".to_string(),
        art_source: None,
        can_play: true,
        can_pause: true,
        can_next: true,
        can_prev: true,
    }
}

#[test]
fn refresh_preserves_selection_until_the_player_leaves() {
    let mut selection = MediaSelection::default();
    selection.set_players(vec![media_info("a", "First"), media_info("b", "Second")]);
    selection.next();
    selection.set_players(vec![
        media_info("c", "New"),
        media_info("a", "First"),
        media_info("b", "Updated"),
    ]);
    assert_eq!(selection.position(), (3, 3));
    assert_eq!(
        selection.current().expect("selected player").title,
        "Updated"
    );
    selection.set_players(vec![media_info("a", "First")]);
    assert_eq!(selection.position(), (1, 1));
    selection.set_players(Vec::new());
    assert_eq!(selection.position(), (0, 0));
    assert!(selection.current().is_none());
}

#[test]
fn arrow_navigation_changes_metadata_and_wraps_without_stale_titles() {
    let mut selection = MediaSelection::default();
    selection.set_players(vec![
        media_info("org.mpris.MediaPlayer2.alpha", "Alpha title"),
        media_info("org.mpris.MediaPlayer2.beta", "Beta title"),
        media_info("org.mpris.MediaPlayer2.gamma", "Gamma title"),
    ]);

    assert_eq!(
        selection.current().map(|info| info.title.as_str()),
        Some("Alpha title")
    );
    selection.next();
    assert_eq!(
        selection.current().map(|info| info.title.as_str()),
        Some("Beta title")
    );
    selection.next();
    assert_eq!(
        selection.current().map(|info| info.title.as_str()),
        Some("Gamma title")
    );
    selection.prev();
    assert_eq!(
        selection.current().map(|info| info.title.as_str()),
        Some("Beta title")
    );
    selection.next();
    selection.next();
    assert_eq!(
        selection.current().map(|info| info.title.as_str()),
        Some("Alpha title")
    );
    selection.prev();
    assert_eq!(
        selection.current().map(|info| info.title.as_str()),
        Some("Gamma title")
    );
}
