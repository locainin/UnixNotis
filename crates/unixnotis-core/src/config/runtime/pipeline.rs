use super::{media, panel, plugins, shell, theme};
use crate::{
    Config, Margins, PanelConfig, PopupConfig, MAX_POPUP_TIMEOUT_MS, PANEL_HEIGHT_PERCENT_DEFAULT,
};

pub(super) const MIN_REFRESH_MS: u64 = 100;
pub(super) const MAX_REFRESH_MS: u64 = 60_000;
pub(super) const MAX_REFRESH_SLOW_MS: u64 = 120_000;
pub(super) const MAX_PANEL_WIDTH: i32 = 4096;
pub(super) const MAX_PANEL_HEIGHT_PERCENT: i32 = 100;
pub(super) const MAX_PANEL_HEIGHT: i32 = 4096;
pub(super) const MAX_POPUP_WIDTH: i32 = 2048;
pub(super) const MAX_SPACING: i32 = 256;
pub(super) const MAX_MARGIN: i32 = 512;
pub(super) const MAX_POPUP_TEXT_LINES: u8 = 12;
pub(super) const MAX_POPUP_PRIMARY_ACTIONS: usize = 8;
pub(super) const MAX_TRANSITION_DURATION_MS: u32 = 5_000;
pub(super) const MAX_CARD_HEIGHT: i32 = 2048;
pub(super) const MAX_MEDIA_ART_SIZE: i32 = 512;
pub(super) const MIN_MEDIA_TITLE_CHAR_LIMIT: usize = 1;
pub(super) const MAX_MEDIA_TITLE_CHAR_LIMIT: usize = 256;
pub(super) const MIN_MEDIA_TEXT_WIDTH_FLOOR: i32 = 48;
pub(super) const MAX_MEDIA_TEXT_WIDTH_FLOOR: i32 = 2048;
pub(super) const MAX_HISTORY_ENTRIES: usize = 5_000;
pub(super) const MAX_HISTORY_ACTIVE: usize = 12;
pub(super) const MAX_BORDER_WIDTH: u8 = 16;
pub(super) const MAX_CARD_RADIUS: u8 = 64;
pub(super) const MAX_CORNER_CUT: u16 = 512;
pub(super) const MAX_DECORATION_HEIGHT: u16 = 128;
pub(super) const MAX_WIDGET_COLUMNS: usize = 8;

pub(in crate::config) fn sanitize_config(config: &mut Config) {
    sanitize_refresh_intervals(config);
    sanitize_panel_geometry(config);
    sanitize_popup_geometry(config);
    sanitize_popup_timeouts(config);
    for rule in &mut config.rules {
        rule.popup_timeout_ms = rule.popup_timeout_ms.map(|ms| ms.min(MAX_POPUP_TIMEOUT_MS));
        rule.transition_duration_ms = rule
            .transition_duration_ms
            .map(|ms| ms.min(MAX_TRANSITION_DURATION_MS));
        for lines in [&mut rule.title_lines, &mut rule.body_lines]
            .into_iter()
            .flatten()
        {
            *lines = (*lines).clamp(1, MAX_POPUP_TEXT_LINES);
        }
    }

    // Media, plugin, and theme rules live in their own files because each has
    // enough edge cases to test directly
    media::sanitize_media_config(config);
    sanitize_history(config);
    plugins::sanitize_widget_configs(config);
    theme::sanitize_theme_config(config);
    shell::warn_missing_shell(config);
}

fn clamp_refresh_interval(value: u64, min: u64, max: u64) -> u64 {
    // Zero keeps the interval disabled instead of forcing polling back on
    if value == 0 {
        return 0;
    }
    value.clamp(min, max)
}

fn sanitize_refresh_intervals(config: &mut Config) {
    let fast = clamp_refresh_interval(
        config.widgets.refresh_interval_ms,
        MIN_REFRESH_MS,
        MAX_REFRESH_MS,
    );
    let mut slow = clamp_refresh_interval(
        config.widgets.refresh_interval_slow_ms,
        MIN_REFRESH_MS,
        MAX_REFRESH_SLOW_MS,
    );

    // Slow polling should never outrun the faster lane when both are enabled
    if fast != 0 && slow != 0 {
        slow = slow.max(fast);
    }

    config.widgets.refresh_interval_ms = fast;
    config.widgets.refresh_interval_slow_ms = slow;
}

fn sanitize_panel_geometry(config: &mut Config) {
    if config.panel.width <= 0 {
        // Negative or zero width cannot map to a usable layer-shell surface
        config.panel.width = PanelConfig::default().width;
    }
    config.panel.width = config.panel.width.clamp(1, MAX_PANEL_WIDTH);

    if config.panel.height <= 0 {
        // Height is a percentage unless height_override is set
        config.panel.height = PANEL_HEIGHT_PERCENT_DEFAULT;
    }
    config.panel.height = config.panel.height.clamp(1, MAX_PANEL_HEIGHT_PERCENT);

    if let Some(height_override) = config.panel.height_override {
        if height_override <= 0 {
            // Invalid overrides are removed so percentage height can take over again
            config.panel.height_override = None;
        } else {
            config.panel.height_override = Some(height_override.clamp(1, MAX_PANEL_HEIGHT));
        }
    }

    panel::sanitize_panel_text(&mut config.panel);
    panel::sanitize_panel_order(&mut config.panel);
    panel::sanitize_dnd_menu(&mut config.panel);
    panel::sanitize_notification_metadata(&mut config.panel.notification_metadata);
    panel::sanitize_widget_grid(&mut config.widgets);

    sanitize_margins(&mut config.panel.margin);
    config.panel.reveal_duration_ms = config
        .panel
        .reveal_duration_ms
        .min(MAX_TRANSITION_DURATION_MS);
    config.panel.empty_offset_top = config.panel.empty_offset_top.clamp(0, MAX_MARGIN);
}

fn sanitize_margins(margins: &mut Margins) {
    margins.top = margins.top.clamp(0, MAX_MARGIN);
    margins.right = margins.right.clamp(0, MAX_MARGIN);
    margins.bottom = margins.bottom.clamp(0, MAX_MARGIN);
    margins.left = margins.left.clamp(0, MAX_MARGIN);
}

fn sanitize_popup_geometry(config: &mut Config) {
    if config.popups.width <= 0 {
        config.popups.width = PopupConfig::default().width;
    }
    config.popups.width = config.popups.width.clamp(1, MAX_POPUP_WIDTH);
    config.popups.spacing = config.popups.spacing.clamp(0, MAX_SPACING);

    sanitize_margins(&mut config.popups.margin);

    // Keep card text and direct action rows bounded so one sender cannot create
    // an unbounded popup surface or an oversized direct-action lane
    // Zero hides the optional conversation visual while preserving application identity
    if config.popups.avatar_size != 0 {
        config.popups.avatar_size = config.popups.avatar_size.clamp(16, 96);
    }
    config.popups.text_spacing = config.popups.text_spacing.min(32);
    config.popups.image_spacing = config.popups.image_spacing.min(32);
    config.popups.thumbnail_size = config.popups.thumbnail_size.clamp(16, 192);
    config.popups.title_lines = config.popups.title_lines.clamp(1, MAX_POPUP_TEXT_LINES);
    config.popups.body_lines = config
        .popups
        .body_lines
        .map(|lines| lines.clamp(1, MAX_POPUP_TEXT_LINES));
    config.popups.max_primary_actions = config
        .popups
        .max_primary_actions
        .min(MAX_POPUP_PRIMARY_ACTIONS);
    config.popups.transition_duration_ms = config
        .popups
        .transition_duration_ms
        .min(MAX_TRANSITION_DURATION_MS);
}

fn sanitize_popup_timeouts(config: &mut Config) {
    // Zero remains the no-timeout sentinel while positive values share one finite domain
    config.popups.default_timeout_ms = config.popups.default_timeout_ms.min(MAX_POPUP_TIMEOUT_MS);
    config.popups.critical_timeout_ms = config
        .popups
        .critical_timeout_ms
        .map(|timeout| timeout.min(MAX_POPUP_TIMEOUT_MS));
}

fn sanitize_history(config: &mut Config) {
    // Active notifications are bounded tighter than history to protect panel layout and memory
    config.history.max_active = config.history.max_active.min(MAX_HISTORY_ACTIVE);
    config.history.max_entries = config.history.max_entries.min(MAX_HISTORY_ENTRIES);
}

#[cfg(test)]
#[path = "tests/pipeline.rs"]
mod tests;
