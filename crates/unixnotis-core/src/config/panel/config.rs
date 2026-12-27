//! Panel layout configuration

use serde::{Deserialize, Serialize};

use super::super::{Anchor, Margins, PanelKeyboardInteractivity, PANEL_HEIGHT_PERCENT_DEFAULT};
use super::{
    default_dnd_menu_choices, default_dnd_menu_triggers, default_panel_action_order,
    default_panel_section_order, default_panel_widget_order, DndMenuChoice, DndMenuTrigger,
    EmptyStateAlignment, NotificationMetadataConfig, PanelActionConfig, PanelActionId,
    PanelClearButtonPlacement, PanelSection, PanelWidgetSection,
};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct PanelConfig {
    pub anchor: Anchor,
    pub margin: Margins,
    pub width: i32,
    /// Vertical size as a percent of usable monitor height
    pub height: i32,
    /// Exact pixel height override for advanced layouts
    pub height_override: Option<i32>,
    pub keyboard_interactivity: PanelKeyboardInteractivity,
    pub output: Option<String>,
    /// Text shown when the notification list is empty
    pub empty_text: String,
    /// Text shown when an active search has no matching notifications
    pub no_matching_text: String,
    /// Main heading shown in the panel header
    pub title: String,
    /// Secondary text shown below the main heading
    pub subtitle: String,
    /// Format the title and subtitle as local time using strftime
    pub clock: bool,
    /// Placeholder text shown in the panel search entry
    pub search_placeholder: String,
    /// GTK icon-theme name used by the UnixNotis-owned search magnifier
    pub search_magnifier_icon: String,
    /// Show the search entry without requiring the search toggle first
    pub search_visible: bool,
    /// Show the total and filtered count beside the title
    pub count_visible: bool,
    /// Counter template beside the heading with `{total}` for all notifications
    pub count_format: String,
    /// Filtered count template with `{matching}` and `{total}`
    pub filtered_count_format: String,
    /// Initial state of the quick settings area
    pub widgets_collapsed: bool,
    /// Place the utility controls beside the heading instead of below it
    pub actions_in_header: bool,
    /// Show the utility action row
    pub action_row_visible: bool,
    /// Interactive distribution of notification arrival times
    pub activity_strip: bool,
    /// Use the panel height as a ceiling for a content-sized notification list
    pub fit_content: bool,
    /// Minimum feed height in logical pixels, capped by the space left below the controls
    pub feed_min_height: u16,
    /// Disable panel motion effects without requiring GTK 4.20 media queries
    pub reduced_motion: bool,
    /// Duration of the search and quick settings reveal in milliseconds
    pub reveal_duration_ms: u32,
    /// Wrap the notification list in a titled section
    pub notification_section_visible: bool,
    /// Let the notification list consume remaining vertical panel space
    pub notification_list_expand: bool,
    /// Show optional notification metadata lanes
    pub notification_metadata_visible: bool,
    /// Text and compact templates rendered inside notification metadata lanes
    pub notification_metadata: NotificationMetadataConfig,
    /// Text wrapping and image position within each notification card
    pub notification_layout: super::PanelNotificationLayout,
    /// Show optional notification image thumbnails in panel rows
    pub notification_thumbnails_visible: bool,
    /// Show bounded conversation avatars in the master-style row image slot
    pub notification_avatars_visible: bool,
    /// Where the "clear all" action is rendered
    pub clear_button_placement: PanelClearButtonPlacement,
    /// Heading shown above toggle-style quick actions
    pub quick_actions_label: String,
    /// Heading shown above stat cards
    pub system_status_label: String,
    /// Optional heading above the card grid
    pub cards_label: String,
    /// Heading shown above the notification list
    pub recent_notifications_label: String,
    /// Optional passive footer label. Empty hides the footer
    pub footer_label: String,
    /// Top-to-bottom panel body section order
    pub section_order: Vec<PanelSection>,
    /// Top-to-bottom widget section order
    pub widget_order: Vec<PanelWidgetSection>,
    /// Left-to-right action order inside the panel action row
    pub action_order: Vec<PanelActionId>,
    /// Widgets collapse/expand action customization
    pub focus_action: PanelActionConfig,
    /// Do-not-disturb action customization
    pub dnd_action: PanelActionConfig,
    /// Input gestures that open the timed DND menu
    pub dnd_menu_triggers: Vec<DndMenuTrigger>,
    /// Typed deadlines shown in the timed DND menu
    pub dnd_menu_choices: Vec<DndMenuChoice>,
    /// Clear-notifications action customization
    pub clear_action: PanelActionConfig,
    /// Search action customization
    pub search_action: PanelActionConfig,
    /// Close action customization
    pub close_action: PanelActionConfig,
    /// Top offset in logical pixels for the empty-state label
    pub empty_offset_top: i32,
    /// Vertical alignment inside the remaining notification area
    pub empty_alignment: EmptyStateAlignment,
    /// Hide the panel when focus leaves the window
    pub close_on_blur: bool,
    /// Close the panel when a different window becomes active (Hyprland only)
    pub close_on_click_outside: bool,
    /// Respect compositor reserved work area when computing height (Hyprland only)
    pub respect_work_area: bool,
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self {
            anchor: Anchor::Right,
            margin: Margins {
                // Tuned for the default control-center layout shipped with UnixNotis
                // Keeps the panel clear of edges and compositor bars without feeling cramped
                top: 16,
                right: 10,
                bottom: 14,
                left: 10,
            },
            width: 420,
            height: PANEL_HEIGHT_PERCENT_DEFAULT,
            height_override: None,
            keyboard_interactivity: PanelKeyboardInteractivity::OnDemand,
            output: None,
            empty_text: "NO NOTIFICATIONS".to_string(),
            no_matching_text: "NO MATCHING NOTIFICATIONS".to_string(),
            title: "Notifications".to_string(),
            subtitle: String::new(),
            clock: false,
            actions_in_header: false,
            search_placeholder: "Search app, title, or message".to_string(),
            search_magnifier_icon: "system-search-symbolic".to_string(),
            search_visible: false,
            count_visible: true,
            count_format: "{total}".into(),
            filtered_count_format: "{matching} / {total}".into(),
            widgets_collapsed: false,
            action_row_visible: true,
            activity_strip: false,
            fit_content: false,
            feed_min_height: 148,
            reduced_motion: false,
            reveal_duration_ms: 180,
            notification_section_visible: false,
            notification_list_expand: true,
            notification_metadata_visible: false,
            notification_metadata: NotificationMetadataConfig::default(),
            notification_layout: super::PanelNotificationLayout::default(),
            notification_thumbnails_visible: false,
            notification_avatars_visible: true,
            clear_button_placement: PanelClearButtonPlacement::ActionRow,
            quick_actions_label: "Quick settings".to_string(),
            system_status_label: "System health".to_string(),
            cards_label: String::new(),
            recent_notifications_label: "Notifications".to_string(),
            footer_label: String::new(),
            section_order: default_panel_section_order(),
            widget_order: default_panel_widget_order(),
            action_order: default_panel_action_order(),
            focus_action: PanelActionConfig::widgets(),
            dnd_action: PanelActionConfig::dnd(),
            dnd_menu_triggers: default_dnd_menu_triggers(),
            dnd_menu_choices: default_dnd_menu_choices(),
            clear_action: PanelActionConfig::clear(),
            search_action: PanelActionConfig::search(),
            close_action: PanelActionConfig::close(),
            empty_offset_top: 24,
            empty_alignment: EmptyStateAlignment::Auto,
            close_on_blur: false,
            close_on_click_outside: true,
            respect_work_area: true,
        }
    }
}
