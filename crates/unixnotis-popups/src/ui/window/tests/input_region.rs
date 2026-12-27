use super::{Bounds, PopupInputRegionState};
use gtk::cairo;

#[test]
fn interactive_region_tracks_surface_size_and_skips_repeats() {
    let state = PopupInputRegionState::new(false);
    let region = state
        .changed_region(Bounds::Surface(320, 180))
        .expect("initial region");
    assert_eq!(region.num_rectangles(), 1);
    assert_eq!(
        region.rectangle(0),
        cairo::RectangleInt::new(0, 0, 320, 180)
    );
    assert!(state.changed_region(Bounds::Surface(320, 180)).is_none());
    let resized = state
        .changed_region(Bounds::Surface(320, 360))
        .expect("second card");
    assert_eq!(
        resized.rectangle(0),
        cairo::RectangleInt::new(0, 0, 320, 360)
    );
}

#[test]
fn hidden_and_click_through_surfaces_share_an_empty_region() {
    let state = PopupInputRegionState::new(true);
    let empty = state.bounds(320, 180, true).expect("click-through");
    assert!(state
        .changed_region(empty)
        .expect("initial region")
        .is_empty());
    state.set_allow_click_through(false);
    let hidden = state.bounds(320, 180, false).expect("hidden");
    assert!(state.changed_region(hidden).is_none());
    let active = state.bounds(320, 180, true).expect("mapped");
    assert!(!state
        .changed_region(active)
        .expect("interactive")
        .is_empty());
    assert!(state.changed_region(hidden).expect("hidden").is_empty());
}

#[test]
fn only_interactive_stacks_wait_for_allocation() {
    let state = PopupInputRegionState::new(false);
    assert!(state.bounds(0, 180, true).is_none());
    assert!(state.bounds(320, 0, true).is_none());
    assert!(state.bounds(0, 180, false).is_some());
    state.set_allow_click_through(true);
    assert!(state.bounds(0, 180, true).is_some());
}

#[test]
fn remap_reapplies_the_same_bounds() {
    let state = PopupInputRegionState::new(false);
    assert!(state.changed_region(Bounds::Surface(320, 180)).is_some());
    state.reset_runtime_state();
    assert!(state.changed_region(Bounds::Surface(320, 180)).is_some());
}
