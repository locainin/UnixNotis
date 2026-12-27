//! Top-level popup event routing and fail-soft configuration reloads

use tracing::debug;
use unixnotis_core::{Config, ControlState, PopupGateState};
use unixnotis_ui::css;

use crate::dbus::UiEvent;

use super::super::window::apply_popup_config;
use super::model::UiState;

impl UiState {
    pub fn handle_event(&mut self, event: UiEvent) {
        match event {
            UiEvent::Disconnected => {
                debug!("UnixNotis control service disconnected");
                self.control_state = ControlState::default();
                self.hidden_popups.clear();
                self.reconcile_seed(Vec::new(), None);
            }
            UiEvent::Seed {
                state,
                candidates,
                commands,
            } => {
                // Install the owner queue before materialization creates callbacks or acknowledgements
                self.command_tx = commands;
                self.control_state = state;
                self.reconcile_seed(candidates, None);
            }
            UiEvent::Refresh {
                state,
                candidates,
                active_order,
            } => {
                // Seed is daemon truth, so filtering uses the newest gate state
                self.control_state = state;
                self.reconcile_seed(candidates, Some(active_order));
            }
            UiEvent::NotificationAdded(notification, show_popup) => {
                if show_popup {
                    debug!(
                        id = notification.id,
                        app = %notification.app_name,
                        "popup added"
                    );
                    self.add_popup(notification);
                }
            }
            UiEvent::NotificationUpdated(notification, show_popup) => {
                debug!(
                    id = notification.id,
                    app = %notification.app_name,
                    "popup updated"
                );
                self.update_popup(notification, show_popup);
            }
            UiEvent::NotificationClosed(key, _reason) => {
                debug!(id = key.id, generation = key.generation, "popup closed");
                self.remove_popup_if_generation(key);
            }
            UiEvent::PopupHidden(key) => {
                debug!(
                    id = key.id,
                    generation = key.generation,
                    "popup banner hidden"
                );
                self.hide_popup_if_generation(key);
            }
            UiEvent::PopupHoverChanged(key, hovered) => {
                // Timer code validates materialization, config, and exact generation
                if hovered {
                    self.pause_popup_hide(key);
                } else {
                    // Stale leave state cannot resume a replacement generation
                    self.resume_popup_hide(key);
                }
            }
            UiEvent::PopupGateChanged(gate) => {
                // Gate updates change only policy fields and preserve unrelated daemon state
                apply_popup_gate(&mut self.control_state, gate);
                self.retain_allowed_popups();
            }
            UiEvent::CssReload(request) => {
                request.begin();
                debug!("popup css reload requested");
                let report = self.css.reload(css::DEFAULT_CSS);
                super::super::css_reload::log_reload_failures(&report, "watcher reload");
                self.invalidate_icon_sources();
            }
            UiEvent::ConfigReload(request) => {
                request.begin();
                debug!("popup config reload requested");
                self.reload_config();
            }
        }
    }

    fn reload_config(&mut self) {
        // Rejected input must leave the complete previous runtime state active
        let config = match Config::load_from_path(&self.config_path) {
            Ok(config) => config,
            Err(err) => {
                super::super::config_reload::log_config_rejection(&err);
                return;
            }
        };
        let theme_base = match Config::config_dir_for_path(&self.config_path) {
            Ok(path) => path,
            Err(_error) => {
                super::super::config_reload::log_theme_resolution_failure("config-directory");
                return;
            }
        };
        let theme_paths = config.resolve_theme_paths_from(&theme_base);

        // Config, generated CSS, and geometry move forward as one accepted snapshot
        let previous = std::mem::replace(&mut self.config, config);
        let old = &previous.popups;
        let new = &self.config.popups;
        let pointer_changed = old.allow_click_through != new.allow_click_through;
        let window_changed = pointer_changed
            || old.anchor != new.anchor
            || old.output != new.output
            || old.margin != new.margin
            || old.spacing != new.spacing
            || old.width != new.width;
        // Disabling pointer handling must not strand an already paused banner
        if pointer_changed || old.pause_on_hover != new.pause_on_hover {
            self.resume_ineligible_hover_pauses();
        }
        debug!("popup config reloaded");
        if self
            .css
            .update_theme(theme_paths, self.config.theme.clone())
        {
            let report = self.css.reload(css::DEFAULT_CSS);
            super::super::css_reload::log_reload_failures(&report, "config reload");
        }
        // Desktop entries and icon themes already have dedicated change monitors
        self.refresh_icon_sources_if_needed();
        if window_changed {
            apply_popup_config(
                &self.popup_window,
                &self.popup_stack,
                &self.config,
                &self.popup_input_region,
            );
        }
        self.refresh_after_config_reload(&previous);
    }
}

pub(super) const fn apply_popup_gate(control_state: &mut ControlState, gate: PopupGateState) {
    // The daemon owns these two fields and sends them as one coherent snapshot
    control_state.dnd_enabled = gate.dnd_enabled;
    control_state.inhibited = gate.inhibited;
}
