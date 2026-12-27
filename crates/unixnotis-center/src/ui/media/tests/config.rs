//! Media configuration reload tests

use gtk::prelude::*;
use unixnotis_core::{hooks, MediaLayout};

use crate::control::UiEvent;
use crate::media::MediaInfo;
use crate::ui::test_state::media_state;

fn sample_media(title: &str) -> MediaInfo {
    MediaInfo {
        bus_name: "org.mpris.MediaPlayer2.test".to_string(),
        identity: "Test Player".to_string(),
        browser_family: None,
        owner_pid: None,
        source_pid_hint: None,
        title: title.to_string(),
        artist: "Artist".to_string(),
        playback_status: "Playing".to_string(),
        art_source: None,
        can_play: true,
        can_pause: true,
        can_next: true,
        can_prev: true,
    }
}

fn find_with_class<T: IsA<gtk::Widget>>(root: &gtk::Widget, class_name: &str) -> Option<T> {
    if root.has_css_class(class_name) {
        return root.clone().downcast::<T>().ok();
    }

    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(label) = find_with_class(&widget, class_name) {
            return Some(label);
        }
        child = widget.next_sibling();
    }
    None
}

#[gtk::test]
fn structural_media_reload_replaces_the_existing_shell() {
    let (_config_dir, mut state) = media_state();
    state.panel_visible = true;
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("Playing")]));
    let original = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("initial media shell should exist");
    let mut config = state.config.clone();
    config.media.layout = MediaLayout::Inline;

    state.apply_media_config(&config);

    let replacement = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("replacement media shell should exist");
    assert_ne!(original, replacement);
    let title = find_with_class::<gtk::Label>(&replacement, hooks::media_shell::TITLE)
        .expect("restored media title");
    assert_eq!(title.text(), "Playing");
    assert!(state
        .media
        .as_ref()
        .expect("media widget should remain active")
        .matches_layout(&config.media));
}

#[gtk::test]
fn light_media_reload_updates_limits_and_reduced_motion_without_rebuilding() {
    const LONG_TITLE: &str = "A title that must overflow the configured four character lane";

    let (_config_dir, mut state) = media_state();
    state
        .media
        .as_mut()
        .expect("initial media widget should exist")
        .update(vec![sample_media(LONG_TITLE)]);
    let original = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("initial media shell should exist");
    let mut config = state.config.clone();
    config.media.title_char_limit = 4;
    config.panel.reduced_motion = true;

    state.apply_media_config(&config);

    let retained = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("media shell should remain attached");
    assert_eq!(original, retained);
    let title = find_with_class::<gtk::Label>(retained.as_ref(), hooks::media_shell::TITLE)
        .expect("media title label should exist");
    assert_eq!(title.width_chars(), 4);
    assert_eq!(title.max_width_chars(), 4);
    assert_eq!(title.text(), LONG_TITLE);
}

#[gtk::test]
fn hidden_media_keeps_only_the_latest_snapshot() {
    let (_config_dir, mut state) = media_state();
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("First")]));
    state.handle_event(UiEvent::MediaUpdated(Vec::new()));
    assert!(state.pending_media.as_ref().is_some_and(Vec::is_empty));
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("Second")]));
    assert_eq!(
        state.pending_media.as_ref().expect("pending snapshot")[0].title,
        "Second"
    );
}

#[gtk::test]
fn reenable_media_restores_an_unchanged_player() {
    let (_dir, mut state) = media_state();
    state.panel_visible = true;
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("Still playing")]));
    let mut config = state.config.clone();
    config.media.enabled = false;
    state.apply_media_config(&config);
    assert!(state.panel.sections.media_container.first_child().is_none());

    // The runtime suppresses duplicate snapshots even after a full refresh
    config.media.enabled = true;
    state.apply_media_config(&config);
    let shell = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("media shell");
    assert!(shell.get_visible());
    let title = find_with_class::<gtk::Label>(&shell, hooks::media_shell::TITLE).expect("title");
    assert_eq!(title.text(), "Still playing");
    assert!(state.pending_media.is_none());
}

#[gtk::test]
fn reenable_media_uses_updates_received_while_disabled() {
    let (_dir, mut state) = media_state();
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("First")]));
    let mut config = state.config.clone();
    config.media.enabled = false;
    state.apply_media_config(&config);
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("Second")]));
    state.apply_panel_request(unixnotis_core::PanelRequest::open());
    assert!(state.media.is_none());
    config.media.enabled = true;
    state.apply_media_config(&config);
    let shell = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("media shell");
    let title = find_with_class::<gtk::Label>(&shell, hooks::media_shell::TITLE).expect("title");
    assert_eq!(title.text(), "Second");

    config.media.enabled = false;
    state.apply_media_config(&config);
    state.handle_event(UiEvent::MediaUpdated(Vec::new()));
    config.media.enabled = true;
    state.apply_media_config(&config);
    assert!(!state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("empty shell")
        .get_visible());
}

#[gtk::test]
fn clearing_visible_media_resets_navigation_and_selection() {
    let (_config_dir, mut state) = media_state();
    state.panel_visible = true;
    state.handle_event(UiEvent::MediaUpdated(vec![
        sample_media("First"),
        sample_media("Second"),
    ]));
    let shell = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("media shell");
    assert!(shell.get_visible());
    state.handle_event(UiEvent::MediaUpdated(Vec::new()));
    assert!(!shell.get_visible());
    let config = state.config.clone();
    state.apply_media_config(&config);
    assert!(!shell.get_visible());
    assert!(state.pending_media.is_none());
}

#[gtk::test]
fn unallocated_media_uses_the_configured_width_without_expanding_the_panel() {
    let (_dir, mut state) = media_state();
    let config = state.config.clone();
    let shell = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("media shell");
    let boundary = shell
        .first_child()
        .and_downcast::<gtk::ScrolledWindow>()
        .expect("media width boundary");
    let row = find_with_class::<gtk::Box>(&shell, hooks::media_shell::ROW).expect("media row");
    for width in [640, 380] {
        state.panel.root.set_width_request(width);
        state.apply_media_config(&config);
        assert_eq!(shell.width_request(), -1);
        assert!(boundary.min_content_width() <= 0);
        assert!(!boundary.propagates_natural_width());
        assert_eq!(row.width_request(), width);
    }
}

#[gtk::test]
fn in_card_navigation_releases_the_card_on_reload() {
    let (_dir, mut state) = media_state();
    let mut config = state.config.clone();
    config.media.navigation_position = unixnotis_core::MediaNavigationPosition::WithControls;
    state.apply_media_config(&config);
    let card = find_with_class::<gtk::Box>(
        state.panel.sections.media_container.upcast_ref(),
        hooks::media_shell::CARD,
    )
    .expect("media card");
    let next = find_with_class::<gtk::Button>(card.upcast_ref(), hooks::media_shell::NAV_NEXT)
        .expect("next player button");
    state.panel_visible = true;
    let mut second = sample_media("Second");
    second.bus_name.push_str(".second");
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("First"), second]));
    state.panel.root.set_width_request(620);
    state.apply_media_config(&config);
    let text = find_with_class::<gtk::Box>(card.upcast_ref(), hooks::media_shell::TEXT)
        .expect("media text");
    let width = text.width_request();
    let title = find_with_class::<gtk::Label>(card.upcast_ref(), hooks::media_shell::TITLE)
        .expect("media title");
    next.emit_clicked();
    assert_eq!(title.text(), "Second");
    assert_eq!(text.width_request(), width);
    let prev = find_with_class::<gtk::Button>(card.upcast_ref(), hooks::media_shell::NAV_PREV)
        .expect("previous player button");
    prev.emit_clicked();
    assert_eq!(title.text(), "First");

    let weak = card.downgrade();
    drop(prev);
    drop(title);
    drop(text);
    drop(next);
    drop(card);
    config.media.enabled = false;
    state.apply_media_config(&config);
    assert!(weak.upgrade().is_none());
}

#[gtk::test]
fn panel_hooks_follow_the_displayed_player_across_reload() {
    let (_dir, mut state) = media_state();
    let root = state.panel.root.clone();
    let mut second = sample_media("Second");
    second.bus_name.push_str(".second");
    second.playback_status = "Paused".into();
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("First"), second]));
    state.apply_panel_request(unixnotis_core::PanelRequest::open());
    assert!(root.has_css_class("unixnotis-media-playing"));
    assert!(!root.has_css_class("unixnotis-media-paused"));

    let next = find_with_class::<gtk::Button>(root.upcast_ref(), hooks::media_shell::NAV_NEXT)
        .expect("next player");
    next.emit_clicked();
    assert!(!root.has_css_class("unixnotis-media-playing"));
    assert!(root.has_css_class("unixnotis-media-paused"));
    let mut config = state.config.clone();
    config.media.layout = MediaLayout::Inline;
    state.apply_media_config(&config);
    assert!(root.has_css_class("unixnotis-media-paused"));

    config.media.enabled = false;
    state.apply_media_config(&config);
    assert!(!root.has_css_class("unixnotis-media-paused"));
    config.media.enabled = true;
    state.apply_media_config(&config);
    assert!(root.has_css_class("unixnotis-media-playing"));
    let mut stopped = sample_media("First");
    stopped.playback_status = "Stopped".into();
    state.handle_event(UiEvent::MediaUpdated(vec![stopped]));
    assert!(!root.has_css_class("unixnotis-media-playing"));
    assert!(!root.has_css_class("unixnotis-media-paused"));
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("Resume")]));
    state.handle_event(UiEvent::MediaUpdated(Vec::new()));
    assert!(!root.has_css_class("unixnotis-media-playing"));
    assert!(!root.has_css_class("unixnotis-media-paused"));
}

#[gtk::test]
fn fitted_feed_gives_space_to_a_live_player_and_reclaims_it() {
    let (_dir, mut state) = media_state();
    state.config.panel.fit_content = true;
    state.config.panel.height = 90;
    state.config.widgets.rows =
        unixnotis_core::Config::parse("[widgets]\nrows=[[{group='player',rows=[['media']]}]]")
            .expect("media-only group")
            .widgets
            .rows;
    state.mount_widget_layout();
    let section = state.panel.sections.media_container.clone();
    assert!(!section.get_visible());
    state.apply_panel_request(unixnotis_core::PanelRequest::open());
    let scroller = state.panel.sections.scroller.clone();
    let initial = scroller.max_content_height();
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("Player")]));
    assert!(section.get_visible());
    assert!(
        scroller.max_content_height() < initial,
        "feed still has {initial}px"
    );
    state.handle_event(UiEvent::MediaUpdated(Vec::new()));
    state.apply_media_config(&state.config.clone());
    assert!(!section.get_visible());
    assert_eq!(scroller.max_content_height(), initial);
}

#[gtk::test]
fn media_reload_uses_the_latest_viewport_width() {
    let (_dir, mut state) = media_state();
    let config = state.config.clone();
    state.panel.root.set_width_request(604);
    state.apply_media_config(&config);
    let media = state
        .panel
        .sections
        .media_container
        .first_child()
        .expect("media shell");
    let boundary = media
        .first_child()
        .and_downcast::<gtk::ScrolledWindow>()
        .expect("media viewport");
    let row = find_with_class::<gtk::Box>(&media, hooks::media_shell::ROW).expect("media row");
    let text =
        find_with_class::<gtk::Box>(&media, hooks::media_shell::TEXT).expect("media text lane");
    let viewport = boundary.hadjustment();
    // Simulate a two-column allocation and then additional padding from a theme
    viewport.set_page_size(400.0);
    state.apply_media_config(&config);
    assert_eq!(row.width_request(), 400);
    let wide = text.width_request();
    viewport.set_page_size(368.0);
    state.apply_media_config(&config);
    assert_eq!(row.width_request(), 368);
    assert!(text.width_request() < wide);
    viewport.set_page_size(400.0);
    state.apply_media_config(&config);
    assert_eq!(text.width_request(), wide);
}

#[gtk::test]
fn allocated_player_keeps_transport_buttons_inside_the_viewport() {
    let (_dir, mut state) = media_state();
    state.panel.root.set_width_request(620);
    state.apply_media_config(&state.config.clone());
    state.panel_visible = true;
    state.handle_event(UiEvent::MediaUpdated(vec![sample_media("Track")]));
    let parent = &state.panel.sections.media_container;
    let media = parent.first_child().expect("media shell");
    let row = find_with_class::<gtk::Box>(&media, hooks::media_shell::ROW).expect("media row");
    // A tiling compositor can override the window's default width, so constrain the cell
    parent.remove(&media);
    let cell = gtk::Box::builder()
        .width_request(460)
        .halign(gtk::Align::Center)
        .build();
    cell.append(&media);
    let window = gtk::Window::builder().child(&cell).build();
    window.present();
    let context = gtk::glib::MainContext::default();
    let settled = context.block_on(gtk::glib::future_with_timeout(
        std::time::Duration::from_secs(2),
        async {
            while media.width() == 0 || row.width() != media.width() {
                gtk::glib::timeout_future(std::time::Duration::from_millis(16)).await;
            }
        },
    ));
    let widths = (row.width(), media.width());
    window.close();
    assert!(settled.is_ok(), "row and viewport widths {widths:?}");
    assert_eq!(widths, (460, 460));
}
