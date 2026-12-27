//! Reload input loading and top-level application flow

use tracing::debug;
use unixnotis_core::{Config, ConfigDiagnostic, ThemePaths};
use unixnotis_ui::css::CssReloadReport;

use super::outcome::{ConfigReloadOutcome, ReloadFailure};
use crate::ui::panel::geometry;
use crate::ui::reload::notices::ReloadNoticeKind;
use crate::ui::UiState;

struct ReloadInputs {
    config: Config,
    diagnostics: Vec<ConfigDiagnostic>,
    theme_paths: ThemePaths,
}

impl UiState {
    pub(in crate::ui) fn reload_config(&mut self) -> ConfigReloadOutcome {
        self.capture_notice_dismissal();
        let ReloadInputs {
            config,
            diagnostics,
            theme_paths,
        } = match self.load_reload_inputs() {
            Ok(reload) => reload,
            Err(failure) => {
                // Log only the stable category because parser errors can contain config text
                tracing::warn!(kind = failure.kind(), "failed to reload config");
                self.show_config_reload_failure(&failure);
                return ConfigReloadOutcome::Rejected { failure };
            }
        };

        // Config and stylesheet events are independent. A skipped read cannot clear a CSS failure
        let css_changed = self.css.update_theme(theme_paths, config.theme.clone());
        let css = if css_changed {
            self.icon_resolver.clear_missing_cache();
            self.css.reload(unixnotis_ui::css::DEFAULT_CSS)
        } else {
            CssReloadReport::default()
        };
        self.apply_config_changes(config, &css);
        debug!("config reloaded");
        ConfigReloadOutcome::Applied { diagnostics, css }
    }

    fn apply_config_changes(&mut self, config: Config, css: &CssReloadReport) {
        let panel_changed = self.config.panel != config.panel;
        let widgets_changed = self.config.widgets != config.widgets;
        let media_changed = self.config.media != config.media;
        let list_changed = panel_changed
            || self.config.history.max_entries != config.history.max_entries
            || self.config.history.transient_to_history != config.history.transient_to_history
            || self.config.theme.notification_corners != config.theme.notification_corners
            || self.config.theme.notification_decoration != config.theme.notification_decoration;
        let old_width = geometry::requested_panel_width(&self.panel.root);
        let height = self.apply_reloaded_geometry(&config);
        let previous_clock = self.clock_due;
        if panel_changed
            || self.config.widgets.density != config.widgets.density
            || self.config.widgets.section_spacing != config.widgets.section_spacing
            || self.config.widgets.slider_spacing != config.widgets.slider_spacing
        {
            self.apply_reloaded_panel(&config);
        }
        // Media consumes the effective panel width after monitor constraints
        if media_changed
            || self.config.panel.reduced_motion != config.panel.reduced_motion
            || old_width != geometry::requested_panel_width(&self.panel.root)
        {
            self.apply_media_config(&config);
        }
        let previous = std::mem::replace(&mut self.config, config);
        // A format change can switch the next deadline between minutes and seconds
        if previous_clock != self.clock_due {
            self.stop_refresh_timer();
        }
        if widgets_changed {
            self.sync_widget_sections(Some(&previous.widgets));
        }
        if previous_clock != self.clock_due && self.panel_visible {
            self.start_refresh_timer();
        }
        if list_changed {
            self.apply_list_config_after_reload();
            self.refresh_counts();
        } else if media_changed || widgets_changed {
            self.sync_widget_visibility();
        }

        let notice_visible = self.reload_notices.visible().is_some();
        self.clear_reload_notice(ReloadNoticeKind::Config);
        if !css.layers.is_empty() {
            self.apply_css_reload_notice(css);
        }
        // Fitted panels need the space left after headings, notices and widgets settle
        if let Some(height) = height {
            geometry::size_content(&self.panel, height, &self.config.panel);
        } else if self.config.panel.fit_content
            && (panel_changed
                || widgets_changed
                || media_changed
                || notice_visible
                || !css.layers.is_empty())
        {
            geometry::refit_content(&self.panel, &self.config, self.work_area);
        }
    }

    fn load_reload_inputs(&self) -> Result<ReloadInputs, ReloadFailure> {
        // The accepted report keeps diagnostics tied to the same config object being applied
        let report =
            Config::load_from_path_with_report(&self.config_path).map_err(ReloadFailure::Config)?;
        unixnotis_core::log_config_diagnostics(&report.diagnostics);
        let config = report.config;
        let theme_base = match Config::config_dir_for_path(&self.config_path) {
            Ok(path) => path,
            Err(err) => return Err(ReloadFailure::ThemeBase(err.to_string())),
        };
        let theme_paths = config.resolve_theme_paths_from(&theme_base);

        Ok(ReloadInputs {
            config,
            diagnostics: report.diagnostics,
            theme_paths,
        })
    }

    pub(in crate::ui) fn reload_css(&mut self) -> CssReloadReport {
        self.capture_notice_dismissal();
        let report = self.css.reload(unixnotis_ui::css::DEFAULT_CSS);
        self.icon_resolver.clear_missing_cache();
        self.apply_css_reload_notice(&report);
        if self.config.panel.fit_content {
            geometry::refit_content(&self.panel, &self.config, self.work_area);
        }
        report
    }
}
