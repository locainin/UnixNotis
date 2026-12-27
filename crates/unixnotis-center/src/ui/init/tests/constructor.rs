use gtk::prelude::*;

#[gtk::test]
fn constructor_builds_disabled_optional_sections_without_reserving_space() {
    let (_config_dir, state) = crate::ui::test_state::state();

    assert!(state.media.is_none());
    assert!(!state.panel.sections.media_container.get_visible());
    assert!(state.volume.is_none());
    assert!(state.brightness.is_none());
    assert!(state.toggles.is_none());
    assert!(state.stats.is_none());
    assert!(state.cards.is_none());
}
