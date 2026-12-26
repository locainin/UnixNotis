//! `UiState` construction flow

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use unixnotis_core::{Config, PanelDebugLevel};

use super::super::{hyprland, icons, panel, widgets, UiState, UiStateInit};
use super::builders::{
    build_media_widget, build_notification_list, build_widget_sections, has_visible_widget_section,
    icon_resolver_for_widgets,
};
use crate::diagnostics::panel_debug as debug;

impl UiState {
    pub fn new(init: UiStateInit) -> Self {
        if let Ok(config_dir) = Config::config_dir_for_path(&init.config_path) {
            // Widget command helpers resolve relative scripts against the active config root
            widgets::configure_command_config_dir(config_dir);
        }

        // Build the panel widget tree first so child widgets can be attached safely
        let panel = panel::build::build_panel_widgets(&init.app, &init.config);
        let scroll_user_generation = Rc::new(Cell::new(0));
        super::super::events::connect_user_scroll_tracking(
            &panel.sections.scroller,
            scroll_user_generation.clone(),
        );
        let icon_resolver = Rc::new(icons::IconResolver::new());
        debug::set_level(PanelDebugLevel::Off);
        let list = build_notification_list(&panel, &init, icon_resolver.clone());

        let dnd_guard = Rc::new(Cell::new(false));
        let search_toggle_guard = Rc::new(Cell::new(false));
        let panel_visible_flag = Arc::new(AtomicBool::new(false));
        let widget_icon_resolver = icon_resolver_for_widgets(&init.config_path);
        let media = build_media_widget(&panel, &init);
        let extra_widgets = build_widget_sections(&panel, &init, &widget_icon_resolver);
        list.set_empty_layout(has_visible_widget_section(&panel));

        panel::header::actions::connect_dnd_toggle(
            &panel,
            dnd_guard.clone(),
            init.command_tx.clone(),
        );
        let dnd_duration_menu = panel::header::dnd::connect_dnd_menu(
            &panel.header.actions.dnd_toggle,
            &init.config.panel,
            init.command_tx.clone(),
        );
        panel::header::actions::connect_clear_button(
            &panel.header.actions.clear_button,
            init.command_tx.clone(),
        );
        panel::header::actions::connect_clear_button(
            &panel.sections.clear_header_button,
            init.command_tx.clone(),
        );
        panel::header::actions::connect_close_button(&panel, init.command_tx.clone());
        panel::header::search::connect_widget_collapse_toggle(
            &panel.header.actions.focus_toggle,
            &panel.sections.widget_revealer,
            init.event_tx.clone(),
        );
        panel.header.activity.connect(&init.event_tx);
        panel::header::search::connect_filter_entry(
            &panel.header.search.entry,
            init.event_tx.clone(),
        );
        panel::header::search::connect_search_toggle(
            &panel.header.actions.search_toggle,
            &panel.header.search.revealer,
            &panel.header.search.entry,
            search_toggle_guard.clone(),
        );
        panel::behavior::autoclose::connect_auto_close(&panel, &init, panel_visible_flag.clone());
        panel::behavior::keyboard::connect_keyboard_shortcuts(
            &panel,
            init.command_tx.clone(),
            scroll_user_generation.clone(),
        );

        if init.config.panel.respect_work_area {
            // Work area is refreshed early to ensure the panel anchors correctly
            hyprland::refresh_reserved_work_area(
                init.config.panel.output.clone(),
                init.event_tx.clone(),
            );
        }

        // Long-lived state owns every channel, guard, and optional widget built above
        Self {
            config: init.config,
            config_path: init.config_path,
            css: init.css,
            dnd_duration_menu,
            panel,
            list,
            icon_resolver,
            widget_icon_resolver,
            dnd_guard,
            dnd_expiration_source: None,
            search_toggle_guard,
            panel_visible: false,
            notifications_changed_while_hidden: false,
            notification_rebuild_generation: Rc::new(Cell::new(0)),
            reset_scroll_on_rebuild: false,
            scroll_user_generation,
            panel_visible_flag,
            work_area: None,
            last_count: None,
            media,
            media_handle: init.media_handle,
            pending_media: None,
            // A separate cleared flag distinguishes no update from an explicit empty snapshot
            pending_media_cleared: false,
            volume: extra_widgets.volume,
            brightness: extra_widgets.brightness,
            toggles: extra_widgets.toggles,
            stats: extra_widgets.stats,
            cards: extra_widgets.cards,
            command_tx: init.command_tx,
            event_tx: init.event_tx,
            widgets_collapsed: false,
            refresh_source: None,
            last_slow_refresh: None,
            // Reload notices preserve independent config and CSS failure identities
            reload_notices: super::super::reload::ReloadNoticeState::default(),
            _runtime: init.runtime,
        }
    }
}
