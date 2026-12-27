use std::collections::HashSet;

use super::MAX_WIDGET_COLUMNS;
use crate::{
    default_panel_action_order, default_panel_section_order, default_panel_widget_order,
    DndMenuChoice, NotificationMetadataConfig, PanelActionConfig, PanelConfig, WidgetsConfig,
};

const MAX_DND_MENU_CHOICES: usize = 16;
const MAX_DND_DURATION_MINUTES: u32 = 525_600;
const MAX_DND_LABEL_CHARS: usize = 96;
const MAX_METADATA_TEXT_CHARS: usize = 128;
const MAX_ICON_NAME_CHARS: usize = 128;

pub(super) fn sanitize_panel_text(panel: &mut PanelConfig) {
    // The stack has two rear widgets and GTK measures gaps as part of each row
    panel.notification_layout.stack_layers = panel.notification_layout.stack_layers.min(2);
    panel.notification_layout.row_spacing = panel.notification_layout.row_spacing.min(32);
    let layout = &mut panel.notification_layout;
    layout.text_spacing = layout.text_spacing.min(32);
    layout.image_spacing = layout.image_spacing.min(32);
    // Visibility is configured separately from the size of each visual role
    panel.notification_layout.avatar_size = panel.notification_layout.avatar_size.clamp(16, 96);
    panel.notification_layout.thumbnail_size =
        panel.notification_layout.thumbnail_size.clamp(16, 192);
    // Text limits bound the height of a single notification card
    panel.notification_layout.title_lines = panel.notification_layout.title_lines.clamp(1, 12);
    panel.notification_layout.body_lines = panel.notification_layout.body_lines.clamp(1, 12);
    // Empty core labels make the panel harder to operate, so restore only required text
    if panel.title.trim().is_empty() {
        panel.title = PanelConfig::default().title;
    }
    if panel.search_magnifier_icon.trim().is_empty() {
        panel.search_magnifier_icon = PanelConfig::default().search_magnifier_icon;
    }
    truncate_chars(&mut panel.search_magnifier_icon, MAX_ICON_NAME_CHARS);
    truncate_chars(&mut panel.count_format, MAX_METADATA_TEXT_CHARS);
    truncate_chars(&mut panel.filtered_count_format, MAX_METADATA_TEXT_CHARS);
    sanitize_action_config(&mut panel.focus_action, PanelActionConfig::widgets);
    sanitize_action_config(&mut panel.dnd_action, PanelActionConfig::dnd);
    sanitize_action_config(&mut panel.clear_action, PanelActionConfig::clear);
    sanitize_action_config(&mut panel.search_action, PanelActionConfig::search);
    sanitize_action_config(&mut panel.close_action, PanelActionConfig::close);
}

pub(super) fn sanitize_panel_order(panel: &mut PanelConfig) {
    sanitize_order(&mut panel.section_order, default_panel_section_order());
    sanitize_order(&mut panel.widget_order, default_panel_widget_order());
    sanitize_order(&mut panel.action_order, default_panel_action_order());
}

pub(super) fn sanitize_dnd_menu(panel: &mut PanelConfig) {
    let mut seen = HashSet::new();
    // An empty trigger list deliberately disables the context menu
    panel
        .dnd_menu_triggers
        .retain(|trigger| seen.insert(*trigger));
    panel.dnd_menu_choices.truncate(MAX_DND_MENU_CHOICES);
    panel.dnd_menu_choices.retain_mut(|choice| {
        let label = choice.label_mut();
        truncate_chars(label, MAX_DND_LABEL_CHARS);
        if label.trim().is_empty() {
            // Empty buttons are unusable and should not occupy menu space
            return false;
        }

        match choice {
            DndMenuChoice::Duration { minutes, .. } => {
                *minutes = (*minutes).clamp(1, MAX_DND_DURATION_MINUTES);
            }
            DndMenuChoice::Tomorrow { hour, minute, .. } => {
                *hour = (*hour).min(23);
                *minute = (*minute).min(59);
            }
            DndMenuChoice::Indefinite { .. } => {}
        }
        true
    });
}

pub(super) fn sanitize_notification_metadata(config: &mut NotificationMetadataConfig) {
    for text in [
        &mut config.critical_label,
        &mut config.low_label,
        &mut config.normal_label,
        &mut config.relative_now,
        &mut config.relative_minutes,
        &mut config.relative_hours,
        &mut config.relative_days,
        &mut config.transient_label,
        &mut config.live_label,
        &mut config.history_label,
        &mut config.action_count_one,
        &mut config.action_count_many,
    ] {
        // Empty metadata text is valid because it hides that optional badge
        truncate_chars(text, MAX_METADATA_TEXT_CHARS);
    }
}

fn sanitize_order<T>(order: &mut Vec<T>, default_order: Vec<T>)
where
    T: Copy + Eq + std::hash::Hash,
{
    // Stock layouts already contain each required section exactly once
    if *order == default_order {
        return;
    }
    if order.is_empty() {
        // An empty order means "use the stock order", not "render no sections"
        *order = default_order;
        return;
    }
    let mut seen = HashSet::new();
    // Keep the first occurrence so user intent survives when duplicates are present
    order.retain(|section| seen.insert(*section));
    for section in default_order {
        if !seen.contains(&section) {
            // Missing sections are appended so future defaults remain reachable after upgrades
            order.push(section);
        }
    }
}

fn sanitize_action_config(config: &mut PanelActionConfig, defaults: fn() -> PanelActionConfig) {
    // Icon-only actions may deliberately omit their label
    let needs_label = !config.icon_only && config.label.trim().is_empty();
    let needs_icon = config.icon.trim().is_empty();
    let needs_tooltip = config.tooltip.trim().is_empty();
    if !needs_label && !needs_icon && !needs_tooltip {
        // Avoid allocating three stock strings for every complete action
        return;
    }

    let default = defaults();
    if needs_label && needs_icon && needs_tooltip {
        // Empty action blocks also inherit the stock icon-only mode
        *config = default;
        return;
    }
    if needs_label {
        config.label = default.label;
    }
    if needs_icon {
        config.icon = default.icon;
    }
    if needs_tooltip {
        config.tooltip = default.tooltip;
    }
}

pub(super) fn sanitize_widget_grid(widgets: &mut WidgetsConfig) {
    const MAX_GAP: u16 = 64;
    widgets.grid_spacing = widgets.grid_spacing.min(u32::from(MAX_GAP));
    widgets.section_spacing = widgets.section_spacing.map(|gap| gap.min(MAX_GAP));
    widgets.slider_spacing = widgets.slider_spacing.map(|gap| gap.min(MAX_GAP));
    widgets.toggle_columns = sanitize_column_count(
        widgets.toggle_columns,
        WidgetsConfig::DEFAULT_TOGGLE_COLUMNS,
    );
    widgets.stat_columns =
        sanitize_column_count(widgets.stat_columns, WidgetsConfig::DEFAULT_STAT_COLUMNS);
    widgets.card_columns =
        sanitize_column_count(widgets.card_columns, WidgetsConfig::DEFAULT_CARD_COLUMNS);
}

fn sanitize_column_count(value: usize, default: usize) -> usize {
    // Zero selects the stock grid because it cannot form a usable layout
    if value == 0 {
        return default;
    }
    value.min(MAX_WIDGET_COLUMNS)
}

fn truncate_chars(value: &mut String, max_chars: usize) {
    // UTF-8 boundaries are found through char indices before truncation
    let Some((index, _)) = value.char_indices().nth(max_chars) else {
        return;
    };
    value.truncate(index);
}
