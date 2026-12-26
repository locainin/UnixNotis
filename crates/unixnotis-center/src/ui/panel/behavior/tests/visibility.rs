use unixnotis_core::PanelAction;

use super::panel_visibility_for_action;

#[test]
fn panel_actions_resolve_open_close_and_both_toggle_edges() {
    assert!(panel_visibility_for_action(false, PanelAction::Open));
    assert!(panel_visibility_for_action(true, PanelAction::Open));
    assert!(!panel_visibility_for_action(false, PanelAction::Close));
    assert!(!panel_visibility_for_action(true, PanelAction::Close));
    assert!(panel_visibility_for_action(false, PanelAction::Toggle));
    assert!(!panel_visibility_for_action(true, PanelAction::Toggle));
}

#[gtk::test]
fn close_clears_the_query_and_restores_configured_search() {
    use gtk::prelude::*;
    let (_config_dir, mut state) = crate::ui::test_state::state();
    state.config.panel.search_visible = true;
    state.panel_visible = true;
    state.panel.header.search.entry.set_text("mail");
    state.list.set_filter_query("mail");
    state.set_visible(false);
    assert!(state.panel.header.search.entry.text().is_empty());
    assert!(!state.list.notification_counts().filter_active);
    assert!(state.panel.header.actions.search_toggle.is_active());
    assert!(state.panel.header.search.revealer.reveals_child());
}
