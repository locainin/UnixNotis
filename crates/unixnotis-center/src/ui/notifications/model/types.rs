//! Core list types shared by the list submodules
//!
//! This keeps state definitions out of `mod.rs` so the folder root stays wiring-only

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use unixnotis_core::{
    CutCorners, EmptyStateAlignment, NotificationMetadataConfig, NotificationView,
};

use super::item::RowItem;

/// Maintains notification data and renders grouped widgets into the panel list
pub struct NotificationList {
    pub(in crate::ui::notifications) store: gio::ListStore,
    pub(in crate::ui) empty_overlay: gtk::Box,
    pub(in crate::ui::notifications) empty_offset_top: i32,
    pub(in crate::ui::notifications) empty_alignment: EmptyStateAlignment,
    pub(in crate::ui) empty_text: String,
    pub(in crate::ui) no_matching_text: String,
    pub(in crate::ui::notifications) entries: HashMap<u32, NotificationEntry>,
    // Keep unfiltered updates constant time even at the history limit
    pub(in crate::ui::notifications) critical_count: usize,
    // Active notifications render first to match the in-flight stack
    pub(in crate::ui::notifications) active_order: VecDeque<u32>,
    // Historical notifications follow active ones in most-recent-first order
    pub(in crate::ui::notifications) history_order: VecDeque<u32>,
    pub(in crate::ui::notifications) group_expanded: HashMap<Rc<str>, bool>,
    pub(in crate::ui::notifications) group_headers: HashMap<Rc<str>, RowItem>,
    pub(in crate::ui::notifications) group_order: Vec<Rc<str>>,
    pub(in crate::ui::notifications) grouped_cache: HashMap<Rc<str>, Vec<u32>>,
    // Tracks the row span for each group to support incremental list updates
    pub(in crate::ui::notifications) group_ranges: HashMap<Rc<str>, GroupRange>,
    pub(in crate::ui::notifications) interned: HashSet<Rc<str>>,
    pub(in crate::ui::notifications) items_scratch: Vec<RowItem>,
    pub(in crate::ui::notifications) needs_rebuild: bool,
    // Groups with pending content or visibility changes since the last flush
    pub(in crate::ui::notifications) dirty_groups: HashSet<Rc<str>>,
    // Normalized filter query for notification search in the panel header
    pub(in crate::ui::notifications) filter_query: Option<FilterQuery>,
    pub(in crate::ui::notifications) time_slice: Option<std::ops::Range<i64>>,
    // Local close handling needs the same transient history rule as the daemon
    pub(in crate::ui::notifications) transient_to_history: bool,
    // Optional metadata lanes stay config-owned so the stock row remains compact
    pub(in crate::ui::notifications) show_notification_metadata: bool,
    pub(in crate::ui::notifications) notification_metadata: Rc<NotificationMetadataConfig>,
    pub(in crate::ui::notifications) notification_corners: CutCorners,
    pub(in crate::ui::notifications) notification_decoration:
        unixnotis_core::NotificationDecorationConfig,
    pub(in crate::ui::notifications) notification_layout: unixnotis_core::PanelNotificationLayout,
    pub(in crate::ui::notifications) show_notification_thumbnails: bool,
    pub(in crate::ui::notifications) show_notification_avatars: bool,
    pub(in crate::ui::notifications) reduced_motion: bool,
    pub(in crate::ui::notifications) max_entries: usize,
}

/// Input settings that influence list rendering and empty-state behavior
pub struct NotificationListConfig {
    pub max_entries: usize,
    pub transient_to_history: bool,
    pub show_notification_metadata: bool,
    pub notification_metadata: NotificationMetadataConfig,
    pub notification_corners: CutCorners,
    pub notification_decoration: unixnotis_core::NotificationDecorationConfig,
    pub notification_layout: unixnotis_core::PanelNotificationLayout,
    pub show_notification_thumbnails: bool,
    pub show_notification_avatars: bool,
    pub reduced_motion: bool,
    pub empty_text: String,
    pub no_matching_text: String,
    pub empty_offset_top: i32,
    pub empty_alignment: EmptyStateAlignment,
}

impl From<&unixnotis_core::Config> for NotificationListConfig {
    fn from(config: &unixnotis_core::Config) -> Self {
        Self {
            max_entries: config.history.max_entries,
            transient_to_history: config.history.transient_to_history,
            show_notification_metadata: config.panel.notification_metadata_visible,
            notification_metadata: config.panel.notification_metadata.clone(),
            notification_corners: config.theme.notification_corners,
            notification_decoration: config.theme.notification_decoration,
            notification_layout: config.panel.notification_layout,
            show_notification_thumbnails: config.panel.notification_thumbnails_visible,
            show_notification_avatars: config.panel.notification_avatars_visible,
            reduced_motion: config.panel.reduced_motion,
            empty_text: config.panel.empty_text.clone(),
            no_matching_text: config.panel.no_matching_text.clone(),
            empty_offset_top: config.panel.empty_offset_top,
            empty_alignment: config.panel.empty_alignment,
        }
    }
}

/// Notification summary for panel classes and header counts
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct NotificationCounts {
    pub(in crate::ui) has_critical: bool,
    pub(in crate::ui) matching: usize,
    pub(in crate::ui) total: usize,
    pub(in crate::ui) filter_active: bool,
}

pub(in crate::ui::notifications) struct NotificationEntry {
    pub(in crate::ui::notifications) view: Rc<NotificationView>,
    pub(in crate::ui::notifications) is_active: bool,
    pub(in crate::ui::notifications) received_at_ms: i64,
    pub(in crate::ui::notifications) app_key: Rc<str>,
    pub(in crate::ui::notifications) item: RowItem,
}

impl NotificationEntry {
    pub(in crate::ui::notifications) fn is_critical(&self) -> bool {
        self.view.urgency == unixnotis_core::Urgency::Critical as u8
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::ui::notifications) struct GroupRange {
    pub(in crate::ui::notifications) start: usize,
    pub(in crate::ui::notifications) len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::notifications) struct FilterQuery {
    // Keep the normalized text compact because this value is cloned and compared
    pub(in crate::ui::notifications) text: Box<str>,
    // ASCII queries can use a byte-wise fast path without allocating a lowered haystack
    pub(in crate::ui::notifications) ascii_only: bool,
}

#[cfg(test)]
#[path = "tests/types.rs"]
mod tests;
