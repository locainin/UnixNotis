//! Row widgets and rendering logic for the notification list
//!
//! Keeps GTK widget creation and updates isolated from list state

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use async_channel::Sender;
use gtk::prelude::*;
use gtk::{self};
use tokio::sync::mpsc;
use tracing::debug;

use crate::control::{UiCommand, UiEvent};

use super::item::{RowData, RowItem, RowKind};
use super::row::group::{build_group_row, clear_group_identity, update_group_row, GroupRowWidgets};
use super::row::{
    build_notification_row, clear_notification_row, update_notification_row, NotificationRowWidgets,
};
use crate::ui::icons::IconResolver;

/// GTK wrapper widgets for each row type
pub(super) struct RowWidgets {
    root: gtk::Box,
    content: RowContent,
    handler: RefCell<Option<(RowItem, gtk::glib::SignalHandlerId)>>,
}

// A recycled list item owns exactly one kind of widget tree
enum RowContent {
    Group(GroupRowWidgets),
    Notification(Box<NotificationRowWidgets>, mpsc::Sender<UiCommand>),
}

thread_local! {
    // GTK owns the ListItem. Its identity is only used for lookup, never dereferenced
    static ROW_WIDGETS: RefCell<HashMap<*mut gtk::ffi::GtkListItem, Rc<RowWidgets>>> =
        RefCell::new(HashMap::new());
}

impl RowWidgets {
    pub(super) fn new(
        kind: RowKind,
        command_tx: mpsc::Sender<UiCommand>,
        event_tx: Sender<UiEvent>,
    ) -> Self {
        let (root, content) = match kind {
            RowKind::GroupHeader => {
                let (root, group) = build_group_row(event_tx);
                (root, RowContent::Group(group))
            }
            RowKind::Notification => {
                let (root, row) = build_notification_row(command_tx.clone());
                (root, RowContent::Notification(Box::new(row), command_tx))
            }
        };
        Self {
            root,
            content,
            handler: RefCell::new(None),
        }
    }

    const fn kind(&self) -> RowKind {
        match self.content {
            RowContent::Group(_) => RowKind::GroupHeader,
            RowContent::Notification(..) => RowKind::Notification,
        }
    }

    fn refresh(&self, data: &RowData, icon_resolver: &IconResolver) {
        // GTK includes these margins when measuring recycled list rows
        self.root
            .set_margin_bottom(i32::from(data.presentation.layout.row_spacing));
        match &self.content {
            RowContent::Group(group) => update_group_row(group, &self.root, data, icon_resolver),
            RowContent::Notification(row, sender) => {
                update_notification_row(row, data, icon_resolver, sender);
            }
        }
    }

    pub(super) fn unbind(&self, icon_resolver: &IconResolver) {
        self.disconnect();
        match &self.content {
            RowContent::Group(group) => clear_group_identity(group, icon_resolver),
            RowContent::Notification(row, _) => clear_notification_row(row, icon_resolver),
        }
    }

    fn disconnect(&self) {
        if let Some((item, handler)) = self.handler.borrow_mut().take() {
            item.disconnect(handler);
        }
    }
}

impl Drop for RowWidgets {
    fn drop(&mut self) {
        self.disconnect();
    }
}

pub(super) fn ensure_row_widgets(
    item: &gtk::ListItem,
    kind: RowKind,
    command_tx: mpsc::Sender<UiCommand>,
    event_tx: Sender<UiEvent>,
) -> Rc<RowWidgets> {
    if let Some(existing) = get_row_widgets(item) {
        if existing.kind() == kind {
            return existing;
        }
    }

    let widgets = Rc::new(RowWidgets::new(kind, command_tx, event_tx));
    set_row_widgets(item, widgets.clone());
    debug!(?kind, "row widgets created");
    widgets
}

pub(super) fn bind_row(
    widgets: Rc<RowWidgets>,
    item: &RowItem,
    data: &RowData,
    icon_resolver: Rc<IconResolver>,
) {
    widgets.disconnect();
    widgets.refresh(data, &icon_resolver);
    // The row owns this connection. The signal must retain neither endpoint
    let binding = Rc::downgrade(&widgets);
    let handler = item.connect_local("updated", false, move |args| {
        let widgets = binding.upgrade()?;
        let item = args.first()?.get::<RowItem>().ok()?;
        let data = item.data();
        if let (RowContent::Notification(row, _), Some(notification)) =
            (&widgets.content, &data.notification)
        {
            if args[1].get::<bool>().expect("text refresh flag") {
                row.refresh_message(notification);
                return None;
            }
        }
        widgets.refresh(&data, &icon_resolver);
        None
    });
    *widgets.handler.borrow_mut() = Some((item.clone(), handler));
}

pub(super) fn set_row_widgets(item: &gtk::ListItem, widgets: Rc<RowWidgets>) {
    // Attach the actual row root whenever the cached widget bundle changes
    item.set_child(Some(&widgets.root));
    let key = item.as_ptr();
    let previous = ROW_WIDGETS.with_borrow_mut(|entries| entries.insert(key, widgets));
    if previous.is_none() {
        // Register once per item, even if a recycled row switches kinds repeatedly
        item.add_weak_ref_notify_local(move || {
            // Drop the bundle outside the map borrow, including during nested GTK teardown
            let _ = ROW_WIDGETS.try_with(|entries| entries.borrow_mut().remove(&key));
        });
    }
}

pub(super) fn get_row_widgets(item: &gtk::ListItem) -> Option<Rc<RowWidgets>> {
    ROW_WIDGETS.with_borrow(|entries| entries.get(&item.as_ptr()).cloned())
}

#[cfg(test)]
#[path = "tests/widgets.rs"]
mod tests;
