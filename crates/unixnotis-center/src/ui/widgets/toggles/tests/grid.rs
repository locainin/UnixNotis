use super::grid::{should_reset_after_action, toggle_action_command};
use unixnotis_core::CommandSpec;

#[test]
fn toggle_action_command_prefers_custom_toggle_command() {
    let toggle_cmd = CommandSpec::direct("scripts/do-anything", [] as [&str; 0]);
    let on_cmd = CommandSpec::direct("turn-on", [] as [&str; 0]);
    let off_cmd = CommandSpec::direct("turn-off", [] as [&str; 0]);

    assert_eq!(
        toggle_action_command(Some(&toggle_cmd), Some(&on_cmd), Some(&off_cmd), true),
        Some(&toggle_cmd)
    );
    assert_eq!(
        toggle_action_command(Some(&toggle_cmd), Some(&on_cmd), Some(&off_cmd), false),
        Some(&toggle_cmd)
    );
}

#[test]
fn toggle_action_command_uses_on_off_when_custom_command_is_absent() {
    let on_cmd = CommandSpec::direct("turn-on", [] as [&str; 0]);
    let off_cmd = CommandSpec::direct("turn-off", [] as [&str; 0]);

    assert_eq!(
        toggle_action_command(None, Some(&on_cmd), Some(&off_cmd), true),
        Some(&on_cmd)
    );
    assert_eq!(
        toggle_action_command(None, Some(&on_cmd), Some(&off_cmd), false),
        Some(&off_cmd)
    );
}

#[test]
fn toggle_action_command_allows_state_only_custom_buttons() {
    assert_eq!(toggle_action_command(None, None, None, true), None);
    assert_eq!(toggle_action_command(None, None, None, false), None);
}

#[test]
fn stateless_toggle_command_resets_after_action() {
    let toggle_cmd = CommandSpec::direct("scripts/do-anything", [] as [&str; 0]);
    let state_cmd = CommandSpec::direct("scripts/state", [] as [&str; 0]);

    assert!(should_reset_after_action(Some(&toggle_cmd), None));
    assert!(!should_reset_after_action(
        Some(&toggle_cmd),
        Some(&state_cmd)
    ));
    assert!(!should_reset_after_action(None, Some(&state_cmd)));
}

#[gtk::test]
fn only_toggles_with_state_commands_require_polling() {
    use unixnotis_core::{IconAssetResolver, ToggleWidgetConfig, WidgetsConfig};

    let resolver = IconAssetResolver::new(std::path::Path::new("."));
    let grid = |config| {
        super::ToggleGrid::new(
            &WidgetsConfig {
                toggles: vec![config],
                toggle_columns: 1,
                ..WidgetsConfig::default()
            },
            &resolver,
        )
        .expect("enabled toggle")
    };
    let mut config = ToggleWidgetConfig {
        enabled: true,
        toggle_cmd: Some(CommandSpec::direct("true", [] as [&str; 0])),
        ..ToggleWidgetConfig::default()
    };
    assert!(!grid(config.clone()).needs_polling());

    config.state_cmd = Some(CommandSpec::direct("printf", ["off"]));
    assert!(grid(config).needs_polling());
}
