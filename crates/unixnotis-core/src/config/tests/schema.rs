use super::*;

#[test]
fn empty_media_uses_defaults() {
    let input = "[media]\n";
    let (config, ignored) = deserialize_config(input).expect("parse current config");

    assert!(ignored.is_empty());
    assert_eq!(
        config.media.local_art_policy,
        crate::MediaLocalArtPolicy::AllAdmitted
    );
}

#[test]
fn schema_preserves_explicit_values() {
    let input = "[panel]\nwidth = 517\n[media]\nlocal_art_policy = \"exact_executable_only\"\nlocal_art_executable_allowlist = [\"/usr/bin/player\"]\n";
    let (config, ignored) = deserialize_config(input).expect("parse explicit current config");

    assert!(ignored.is_empty());
    assert_eq!(config.panel.width, 517);
    assert_eq!(
        config.media.local_art_policy,
        crate::MediaLocalArtPolicy::ExactExecutableOnly
    );
    assert_eq!(
        config.media.local_art_executable_allowlist,
        ["/usr/bin/player"]
    );
}

#[test]
fn schema_reports_unknown_keys_without_rejecting_valid_fields() {
    let input = "[panel]\nwidth = 500\nunknown_panel_key = true\n";
    let (config, ignored) = deserialize_config(input).expect("parse current config");

    assert_eq!(config.panel.width, 500);
    assert_eq!(ignored, ["panel.unknown_panel_key"]);
}

#[test]
fn non_table_configuration_root_is_rejected() {
    let error = deserialize_config("[1, 2, 3]").expect_err("reject non-table TOML root");

    assert!(!error.is_empty());
}
