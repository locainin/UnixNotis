use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use unixnotis_core::MediaConfig;

use crate::media::{MediaHandle, MediaInfo};

use super::build::{build_media_widget, MediaWidgetParts};
use super::layout::{
    marquee_width_for_shell, marquee_width_for_shell_player_count, media_content_width,
};
use super::selection::MediaSelection;
use super::shell::MediaShellConfig;

pub struct MediaWidget {
    parts: Rc<MediaWidgetParts>,
    selection: Rc<RefCell<MediaSelection>>,
}

impl MediaWidget {
    pub(in crate::ui) fn new(
        panel: &crate::ui::panel::widgets::PanelWidgets,
        handle: MediaHandle,
        panel_width: i32,
        config: &MediaConfig,
    ) -> Self {
        let selection = Rc::new(RefCell::new(MediaSelection::default()));
        let shell = MediaShellConfig::from_config(config);
        let parts = Rc::new(build_media_widget(
            &panel.root,
            &handle,
            selection.clone(),
            panel_width,
            config,
            &shell,
        ));
        // Collapse the outer section and its row spacing when the last player leaves
        parts
            .root
            .bind_property("visible", &panel.sections.media_container, "visible")
            .sync_create()
            .build();
        panel.sections.media_container.append(&parts.root);

        // The buttons can live inside the card itself. Weak ownership breaks that cycle
        // and lets both callbacks see the current layout after a width change
        for (button, navigate) in [
            (
                &parts.nav_prev,
                MediaSelection::prev as fn(&mut MediaSelection),
            ),
            (&parts.nav_next, MediaSelection::next),
        ] {
            let parts = Rc::downgrade(&parts);
            let selection = selection.clone();
            button.connect_clicked(move |_| {
                if let Some(parts) = parts.upgrade() {
                    navigate(&mut selection.borrow_mut());
                    parts.render_selection(&selection.borrow());
                }
            });
        }
        // GTK accounts for group spans, padding and borders in the actual viewport
        // Only resize the inner row so a player can never widen its own column
        let weak = Rc::downgrade(&parts);
        let selected = selection.clone();
        parts
            .width_boundary
            .hadjustment()
            .connect_page_size_notify(move |_| {
                // During allocation GTK discards resize requests on the row. Apply the
                // latest viewport width at idle, without keeping a retired shell alive
                let weak = weak.clone();
                let selected = selected.clone();
                gtk::glib::idle_add_local_once(move || {
                    if let Some(parts) = weak.upgrade() {
                        let width = parts.width_boundary.hadjustment().page_size() as i32;
                        if width > 0 {
                            parts.fit_row(width, selected.borrow().players.len());
                        }
                    }
                });
            });
        Self { parts, selection }
    }

    pub(in crate::ui) fn update(&self, infos: Vec<MediaInfo>) {
        self.selection.borrow_mut().set_players(infos);
        self.parts.render_selection(&self.selection.borrow());
    }

    pub(in crate::ui::media) fn into_players(self) -> Vec<MediaInfo> {
        self.selection.take().players
    }

    pub(in crate::ui::media) fn inherit_selection(&self, previous: &Self) {
        // The old shell is detached. Move both the players and the current index as one value
        self.selection.replace(previous.selection.take());
        self.parts.render_selection(&self.selection.borrow());
    }

    pub(in crate::ui) fn set_reduced_motion(&self, reduced_motion: bool) {
        self.parts
            .card
            .title_label
            .set_reduced_motion(reduced_motion);
    }

    pub(in crate::ui) fn matches_layout(&self, config: &MediaConfig) -> bool {
        self.parts.shell == MediaShellConfig::from_config(config)
    }

    pub(in crate::ui) fn apply_layout(&self, panel_width: i32, config: &MediaConfig) {
        let selection = self.selection.borrow();
        let viewport = self.parts.width_boundary.hadjustment().page_size() as i32;
        let width = if viewport > 0 {
            viewport
        } else {
            media_content_width(panel_width)
        };
        self.parts.fit_row(width, selection.players.len());
        let card = &self.parts.card;
        card.apply_display_config(config);
        card.title_label
            .update_limits(card.applied_text_width.get(), config.title_char_limit);
        self.parts.render_selection(&selection);
    }
}

pub(in crate::ui::media) fn sync_playback_classes(root: &gtk::Box, current: Option<&MediaInfo>) {
    use crate::ui::panel::set_class_state;
    use unixnotis_core::hooks::panel_shell;

    let status = current.map(|info| info.playback_status.as_str());
    set_class_state(root, panel_shell::MEDIA_PLAYING, status == Some("Playing"));
    set_class_state(root, panel_shell::MEDIA_PAUSED, status == Some("Paused"));
}

impl MediaWidgetParts {
    fn fit_row(&self, width: i32, players: usize) {
        if self.row.width_request() != width {
            self.row.set_width_request(width);
            self.card
                .multi_player_text_width
                .set(marquee_width_for_shell(&self.shell, width));
            self.card
                .single_player_text_width
                .set(marquee_width_for_shell_player_count(
                    &self.shell,
                    width,
                    false,
                ));
        }
        self.card.apply_player_count_width(players);
    }

    fn render_selection(&self, selection: &MediaSelection) {
        // Both snapshot updates and local navigation render through this path
        let current = selection.current();
        sync_playback_classes(&self.panel_root, current);
        if let Some(info) = current {
            let (current, total) = selection.position();
            self.card.apply_player_count_width(total);
            self.card.update(info, current, total);
            self.root.set_visible(true);
        } else {
            self.root.set_visible(false);
        }

        let multiple = selection.has_multiple();
        for button in [&self.nav_prev, &self.nav_next] {
            button.set_sensitive(multiple);
            button.set_visible(multiple);
        }
    }
}
