//! Notification list row data and GTK object bindings

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use glib::subclass::prelude::*;
use gtk::glib;
use gtk::glib::object::ObjectExt;
use unixnotis_core::{CutCorners, NotificationMetadataConfig, NotificationView};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    GroupHeader,
    Notification,
}

#[derive(Debug, Clone)]
pub struct RowPresentation {
    // Local receipt timestamp supports relative badges without changing D-Bus payloads
    pub received_at_ms: i64,
    // Optional lanes are disabled by default to preserve the compact stock card
    pub show_metadata: bool,
    pub show_thumbnail: bool,
    pub show_avatar: bool,
    // Runtime motion policy keeps recycled row revealers in sync with panel settings
    pub reduced_motion: bool,
    // Shared config avoids cloning every metadata string into every row snapshot
    pub metadata: Rc<NotificationMetadataConfig>,
    // Card clipping follows theme reloads through the same row refresh path
    pub card_corners: CutCorners,
    pub decoration: unixnotis_core::NotificationDecorationConfig,
    pub layout: unixnotis_core::PanelNotificationLayout,
}

impl Default for RowPresentation {
    fn default() -> Self {
        Self {
            received_at_ms: 0,
            show_metadata: false,
            show_thumbnail: false,
            show_avatar: true,
            reduced_motion: false,
            metadata: Rc::new(NotificationMetadataConfig::default()),
            card_corners: CutCorners::default(),
            decoration: unixnotis_core::NotificationDecorationConfig::default(),
            layout: unixnotis_core::PanelNotificationLayout::default(),
        }
    }
}

impl PartialEq for RowPresentation {
    fn eq(&self, other: &Self) -> bool {
        (!self.show_metadata || self.received_at_ms == other.received_at_ms)
            && self.show_metadata == other.show_metadata
            && self.show_thumbnail == other.show_thumbnail
            && self.show_avatar == other.show_avatar
            && self.reduced_motion == other.reduced_motion
            && Rc::ptr_eq(&self.metadata, &other.metadata)
            && self.card_corners == other.card_corners
            && self.decoration == other.decoration
            && self.layout == other.layout
    }
}

impl Eq for RowPresentation {}

#[derive(Debug, Clone)]
pub struct RowData {
    pub kind: RowKind,
    pub id: u32,
    pub group_key: Rc<str>,
    pub count: u32,
    pub expanded: bool,
    // True when this notification previews a collapsed multi-item group
    pub collapsed_group_preview: bool,
    // Rear silhouettes cap at two layers while the count keeps the exact total
    pub stack_depth: u8,
    pub is_active: bool,
    pub presentation: RowPresentation,
    pub notification: Option<Rc<NotificationView>>,
}

impl Default for RowData {
    fn default() -> Self {
        // Empty notification data is safe for a newly allocated GTK object
        Self {
            kind: RowKind::Notification,
            id: 0,
            group_key: Rc::from(""),
            count: 0,
            expanded: false,
            collapsed_group_preview: false,
            stack_depth: 0,
            is_active: false,
            presentation: RowPresentation::default(),
            notification: None,
        }
    }
}

impl RowData {
    pub const fn group_header(
        group_key: Rc<str>,
        count: usize,
        expanded: bool,
        sample: Rc<NotificationView>,
        presentation: RowPresentation,
    ) -> Self {
        // Group rows carry one sample only for shared app presentation
        Self {
            kind: RowKind::GroupHeader,
            id: 0,
            group_key,
            count: count as u32,
            expanded,
            collapsed_group_preview: false,
            stack_depth: 0,
            is_active: false,
            presentation,
            notification: Some(sample),
        }
    }

    pub fn notification(
        group_key: Rc<str>,
        notification: Rc<NotificationView>,
        collapsed_group_preview: bool,
        stack_depth: u8,
        expanded: bool,
        is_active: bool,
        presentation: RowPresentation,
    ) -> Self {
        // Notification rows own the complete immutable render snapshot
        Self {
            kind: RowKind::Notification,
            id: notification.id,
            group_key,
            count: 0,
            expanded,
            collapsed_group_preview,
            stack_depth: stack_depth.min(presentation.layout.stack_layers),
            is_active,
            presentation,
            notification: Some(notification),
        }
    }

    // Only flat cards need their own identity, even singletons have a header when grouped
    pub fn group_owns_identity(&self) -> bool {
        self.presentation.layout.grouping != unixnotis_core::NotificationGrouping::Flat
    }

    fn same_layout(&self, other: &Self) -> bool {
        // Pointer identity avoids deep comparisons of already interned snapshots
        self.kind == other.kind
            && self.id == other.id
            && Rc::ptr_eq(&self.group_key, &other.group_key)
            && self.count == other.count
            && self.expanded == other.expanded
            && self.collapsed_group_preview == other.collapsed_group_preview
            && self.stack_depth == other.stack_depth
            && self.is_active == other.is_active
            && self.presentation == other.presentation
    }

    fn is_equivalent(&self, other: &Self) -> bool {
        self.same_layout(other)
            && Self::same_notification(self.kind, &self.notification, &other.notification)
    }

    fn same_notification(
        kind: RowKind,
        left: &Option<Rc<NotificationView>>,
        right: &Option<Rc<NotificationView>>,
    ) -> bool {
        match (left, right) {
            // Matching shared snapshots guarantee matching notification contents
            (None, None) => true,
            (Some(left), Some(right)) => {
                // Headers draw only attribution and app branding. A changed message
                // must update the card without restarting the header icon pipeline
                Rc::ptr_eq(left, right)
                    || (kind == RowKind::GroupHeader
                        && left.attribution == right.attribution
                        && left.image.claimed_theme_icon == right.image.claimed_theme_icon
                        && left.image.claimed_desktop_id == right.image.claimed_desktop_id)
            }
            _ => false,
        }
    }
}

mod imp {
    use super::{glib, ObjectImpl, ObjectSubclass, OnceLock, RefCell, RowData};
    use glib::prelude::StaticType;

    #[derive(Default)]
    pub struct RowItem {
        pub data: RefCell<RowData>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RowItem {
        const NAME: &'static str = "UnixNotisRowItem";
        type Type = super::RowItem;
    }

    impl ObjectImpl for RowItem {
        fn signals() -> &'static [glib::subclass::Signal] {
            // Signal metadata is allocated once for every row instance
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| {
                vec![glib::subclass::Signal::builder("updated")
                    .param_types([bool::static_type()])
                    .build()]
            })
        }
    }
}

glib::wrapper! {
    pub struct RowItem(ObjectSubclass<imp::RowItem>);
}

impl RowItem {
    pub fn new(data: RowData) -> Self {
        // Initial data is installed before the object reaches a list binding
        let item: Self = glib::Object::new::<Self>();
        item.imp().data.replace(data);
        item
    }

    pub fn update(&self, data: RowData) {
        // Even when header pixels stay unchanged, release the previous sample and
        // retain the current generation for later binds. Drop the borrow before emitting
        let previous = self.imp().data.replace(data);
        let current = self.imp().data.borrow();
        if previous.is_equivalent(&current) {
            return;
        }
        // A hidden receipt time can advance without invalidating card geometry
        let text_only = current.kind == RowKind::Notification
            && !current.presentation.show_metadata
            && previous.same_layout(&current)
            && previous
                .notification
                .as_deref()
                .zip(current.notification.as_deref())
                .is_some_and(|(old, new)| unixnotis_ui::presentation::reusable_content(old, new));
        drop(current);
        self.emit_by_name::<()>("updated", &[&text_only]);
    }

    pub fn data(&self) -> RowData {
        // Callers receive a snapshot so no RefCell borrow crosses GTK callbacks
        self.imp().data.borrow().clone()
    }
}

#[cfg(test)]
#[path = "tests/item.rs"]
mod tests;
