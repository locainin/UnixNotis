use super::super::*;
use crate::Config;

#[test]
fn media_lists_use_current_names() {
    let mut config: Config = toml::from_str(
        r#"
        [media]
        allowlist = ["Spotify"]
        denylist = ["Playerctld"]
        "#,
    )
    .expect("config should parse");
    sanitize_config(&mut config);

    assert_eq!(config.media.allowlist, vec!["spotify".to_string()]);
    assert_eq!(config.media.denylist, vec!["playerctld".to_string()]);
}

#[test]
fn sanitize_normalizes_media_tokens() {
    // Token lists should be lowercase, non-empty, and duplicate-free
    let mut config = Config::default();
    config.media.allowlist = vec![
        "Spotify".to_string(),
        " ".to_string(),
        "spotify".to_string(),
    ];
    config.media.denylist = vec!["Playerctld".to_string(), "playerctld".to_string()];
    config.media.browser_tokens = vec!["FireFox".to_string(), String::new(), "firefox".to_string()];
    sanitize_config(&mut config);

    assert_eq!(config.media.allowlist, vec!["spotify".to_string()]);
    assert_eq!(config.media.denylist, vec!["playerctld".to_string()]);
    assert_eq!(config.media.browser_tokens, vec!["firefox".to_string()]);
    assert_eq!(
        config.media.remote_art_policy,
        crate::MediaRemoteArtPolicy::NativeOnly
    );
}

#[test]
fn media_layout_and_metadata_flags_parse_cleanly() {
    let mut config: Config = toml::from_str(
        r#"
        [media]
        layout = "showcase"
        show_source = false
        show_position = false
        show_artist = false
        show_title = false
        show_art = false
        show_controls = false
        show_navigation = false
        title_fallback = "empty"
        position_format = "current"
        art_position = "top"
        controls_position = "side"
        navigation_position = "external"
        art_size_px = 88
        text_width_floor_px = 192
        content_spacing_px = 12
        control_spacing_px = 10
        navigation_spacing_px = 14
        [media.source_aliases]
        spotify = "Spotify Player"
        "#,
    )
    .expect("config should parse");
    sanitize_config(&mut config);

    assert_eq!(config.media.layout, crate::MediaLayout::Showcase);
    assert!(!config.media.show_source);
    assert!(!config.media.show_position);
    assert!(!config.media.show_artist);
    assert!(!config.media.show_title);
    assert!(!config.media.show_art);
    assert!(!config.media.show_controls);
    assert!(!config.media.show_navigation);
    assert_eq!(
        config.media.title_fallback,
        crate::MediaTitleFallback::Empty
    );
    assert_eq!(
        config.media.position_format,
        crate::MediaPositionFormat::Current
    );
    assert_eq!(config.media.art_position, crate::MediaArtPosition::Top);
    assert_eq!(
        config.media.controls_position,
        crate::MediaControlsPosition::Side
    );
    assert_eq!(
        config.media.navigation_position,
        crate::MediaNavigationPosition::External
    );
    assert_eq!(config.media.art_size_px, 88);
    assert_eq!(config.media.text_width_floor_px, 192);
    assert_eq!(config.media.content_spacing_px, 12);
    assert_eq!(config.media.control_spacing_px, 10);
    assert_eq!(config.media.navigation_spacing_px, 14);
    assert_eq!(
        config
            .media
            .source_aliases
            .get("spotify")
            .map(String::as_str),
        Some("Spotify Player")
    );
}

#[test]
fn sanitize_clamps_media_geometry_and_aliases() {
    let mut config = Config::default();
    config.media.title_char_limit = 0;
    config.media.art_size_px = -10;
    config.media.text_width_floor_px = -1;
    config.media.content_spacing_px = -4;
    config.media.control_spacing_px = 999;
    config.media.navigation_spacing_px = 999;
    config.media.card_height_px = Some(-2);
    config
        .media
        .source_aliases
        .insert(" Spotify ".to_string(), " Spotify App ".to_string());
    config
        .media
        .source_aliases
        .insert(" ".to_string(), "ignored".to_string());
    config
        .media
        .source_aliases
        .insert("vlc".to_string(), " ".to_string());

    sanitize_config(&mut config);

    assert_eq!(config.media.title_char_limit, 1);
    assert_eq!(
        config.media.art_size_px,
        crate::MediaConfig::default().art_size_px
    );
    assert_eq!(
        config.media.text_width_floor_px,
        crate::MediaConfig::default().text_width_floor_px
    );
    assert_eq!(config.media.content_spacing_px, 0);
    assert_eq!(config.media.control_spacing_px, MAX_SPACING);
    assert_eq!(config.media.navigation_spacing_px, MAX_SPACING);
    assert_eq!(config.media.card_height_px, None);
    assert_eq!(config.media.source_aliases.len(), 1);
    assert_eq!(
        config
            .media
            .source_aliases
            .get("spotify")
            .map(String::as_str),
        Some("Spotify App")
    );
}

#[test]
fn sanitize_keeps_first_alias_when_lowercase_keys_collide() {
    let mut config = Config::default();
    config
        .media
        .source_aliases
        .insert("Spotify".to_string(), "Spotify Desktop".to_string());
    config
        .media
        .source_aliases
        .insert("spotify".to_string(), "Spotify Web".to_string());

    sanitize_config(&mut config);

    assert_eq!(config.media.source_aliases.len(), 1);
    assert_eq!(
        config
            .media
            .source_aliases
            .get("spotify")
            .map(String::as_str),
        Some("Spotify Desktop")
    );
}
