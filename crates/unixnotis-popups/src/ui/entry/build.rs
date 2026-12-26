//! Popup entry lifecycle and high-level card assembly

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::Align;
use unixnotis_core::{hooks, NotificationKey, NotificationView, PopupTransition};
use unixnotis_ui::CutCorner;

use super::super::popups::PopupHideTimer;
use super::super::window::refresh_popup_input_region;
use super::super::UiState;
use super::activation::connect_default_action;
use super::builders::{
    build_action_row, build_close_button, build_inline_reply, build_popup_content,
};
use super::commands::try_send_command;
use super::presentation::PopupEntryViewModel;
use super::PopupVisibilityBinding;
use crate::dbus::UiCommand;

pub(in crate::ui) struct PopupEntry {
    // Keep the last payload so seed reconcile can detect real content changes
    pub(in crate::ui) notification: NotificationView,
    // Rows built before an icon-source change must be rebuilt on the next update
    pub(in crate::ui) icon_source_generation: u64,
    // Hidden backlog rows stay lightweight until they enter the visible slice
    pub(in crate::ui) revealer: Option<gtk::Revealer>,
    pub(in crate::ui) root: Option<gtk::Box>,
    pub(in crate::ui) visibility: Option<PopupVisibilityBinding>,
    // Timer internals stay centralized in the popup timeout module
    pub(in crate::ui) hide_timer: PopupHideTimer,
}

impl PopupEntry {
    pub(in crate::ui) const fn queued(
        notification: NotificationView,
        icon_source_generation: u64,
    ) -> Self {
        // Backlog rows start as plain data and only grow GTK nodes when they become visible
        Self {
            notification,
            icon_source_generation,
            revealer: None,
            root: None,
            visibility: None,
            hide_timer: PopupHideTimer::new(),
        }
    }

    pub(in crate::ui) const fn is_materialized(&self) -> bool {
        // Both widgets must exist before stack operations can touch this row safely
        self.revealer.is_some() && self.root.is_some()
    }
}

impl UiState {
    pub(in crate::ui) fn build_popup_entry(&mut self, mut entry: PopupEntry) -> PopupEntry {
        // Keep the queued payload and timer intact while attaching the GTK tree
        let root = self.build_popup_root(&entry.notification);
        let (revealer, visibility) = self.build_popup_revealer(&root, entry.notification.key());
        entry.icon_source_generation = self.icon_source_generation;
        entry.revealer = Some(revealer);
        entry.root = Some(root);
        entry.visibility = Some(visibility);
        entry
    }

    pub(in crate::ui) fn build_popup_root(&mut self, notification: &NotificationView) -> gtk::Box {
        let view = PopupEntryViewModel::for_notification(notification);
        let root = build_card_root(&view);
        let close = build_close_button();
        let rendered = build_popup_content(self, notification, &view);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_hexpand(true);

        // Builder results feed stable state classes used by user themes
        set_class_state(&root, hooks::popup_card::HAS_ICON, rendered.has_icon);
        set_class_state(&root, hooks::popup_card::NO_ICON, !rendered.has_icon);
        set_class_state(&root, hooks::popup_card::HAS_IMAGE, rendered.has_image);
        content.append(&rendered.widget);

        if let Some(reply) = build_inline_reply(
            notification,
            &view,
            &self.command_tx,
            popup_duration(
                self.config.panel.reduced_motion,
                self.config.popups.transition,
                self.config.popups.transition_duration_ms,
            ),
        ) {
            content.append(&reply);
        }
        if let Some(actions) = build_action_row(
            &self.command_tx,
            notification.key(),
            &view,
            self.config.popups.max_primary_actions,
        ) {
            content.append(&actions);
        }

        // The close control floats above content and never consumes metadata width
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&content));
        close.set_halign(gtk::Align::End);
        close.set_valign(gtk::Align::Start);
        close.set_margin_top(2);
        close.set_margin_end(2);
        overlay.add_overlay(&close);
        root.append(&overlay);

        connect_close_action(&close, notification.key(), &self.command_tx);
        connect_default_action(&root, notification.key(), &view, &self.command_tx);
        if let Some(sender) = self.popup_event_tx.as_ref() {
            connect_hover_events(&root, notification.key(), sender);
        }
        root
    }

    // Creation, config reload, and payload replacement share the same card composition
    pub(in crate::ui) fn configure_popup_revealer(
        &self,
        revealer: &gtk::Revealer,
        root: &gtk::Box,
    ) {
        configure_popup_transition(
            revealer,
            self.config.panel.reduced_motion,
            self.config.popups.transition,
            self.config.popups.transition_duration_ms,
        );
        let card: gtk::Widget = if self.config.theme.notification_corners.is_active() {
            // Clip only the card so decorative bands can extend beyond its silhouette
            CutCorner::new(root, self.config.theme.notification_corners).upcast()
        } else {
            root.clone().upcast()
        };
        let decoration_config = self.config.theme.notification_decoration;
        if decoration_config.top_height == 0 && decoration_config.bottom_height == 0 {
            // The default layout keeps its existing widget tree and measurements
            revealer.set_child(Some(&card));
        } else {
            let decoration = unixnotis_ui::NotificationDecoration::new(&card, decoration_config);
            revealer.set_child(Some(decoration.widget()));
        }
    }

    fn build_popup_revealer(
        &self,
        root: &gtk::Box,
        key: NotificationKey,
    ) -> (gtk::Revealer, PopupVisibilityBinding) {
        // Revealers keep entry animations out of the popup list bookkeeping
        let revealer = gtk::Revealer::new();
        revealer.add_css_class("unixnotis-popup-revealer");
        self.configure_popup_revealer(&revealer, root);
        // Visibility is driven centrally so only rows inside max_visible animate in
        revealer.set_reveal_child(false);

        let popup_window = self.popup_window.clone();
        let popup_stack = self.popup_stack.clone();
        let popup_input_region = self.popup_input_region.clone();
        let command_tx = self.command_tx.clone();
        let visibility = PopupVisibilityBinding::new(key);
        revealer.connect_notify_local(Some("child-revealed"), {
            let reveal_window = popup_window.clone();
            let reveal_command_tx = command_tx.clone();
            let reveal_visibility = visibility.clone();
            move |revealer, _| {
                // Both animated and immediate hides finish here, including reduced motion
                if !revealer.reveals_child()
                    && !revealer.is_child_revealed()
                    && revealer.parent().is_some()
                {
                    popup_stack.remove(revealer);
                }
                // Refresh after reveal so actions never inherit an earlier empty input region
                refresh_popup_input_region(&reveal_window, &popup_stack, &popup_input_region);
                reveal_visibility.report_if_visible(revealer, &reveal_window, &reveal_command_tx);
            }
        });
        revealer.connect_map({
            let visibility = visibility.clone();
            move |revealer| {
                // Reduced-motion rows may finish revealing before their surface maps
                visibility.report_if_visible(revealer, &popup_window, &command_tx);
            }
        });

        (revealer, visibility)
    }
}

const fn popup_duration(
    reduced_motion: bool,
    transition: PopupTransition,
    duration_ms: u32,
) -> u32 {
    if reduced_motion || matches!(transition, PopupTransition::None) {
        0
    } else {
        duration_ms
    }
}

fn configure_popup_transition(
    revealer: &gtk::Revealer,
    reduced_motion: bool,
    transition: PopupTransition,
    duration_ms: u32,
) {
    use gtk::RevealerTransitionType as Motion;
    let duration = popup_duration(reduced_motion, transition, duration_ms);
    let kind = match transition {
        _ if duration == 0 => Motion::None,
        PopupTransition::Fade => Motion::Crossfade,
        PopupTransition::SlideDown => Motion::SlideDown,
        PopupTransition::SlideUp => Motion::SlideUp,
        PopupTransition::SlideLeft => Motion::SlideLeft,
        PopupTransition::SlideRight => Motion::SlideRight,
        PopupTransition::None => Motion::None,
    };
    revealer.set_transition_type(kind);
    revealer.set_transition_duration(duration);
}

fn connect_hover_events(
    root: &gtk::Box,
    key: NotificationKey,
    sender: &async_channel::Sender<crate::dbus::UiEvent>,
) {
    // One controller on the full card avoids enter/leave churn between child widgets
    let motion = gtk::EventControllerMotion::new();
    let latest_hovered = Rc::new(Cell::new(false));
    let dispatch_pending = Rc::new(Cell::new(false));
    let entered_latest = Rc::clone(&latest_hovered);
    let entered_pending = Rc::clone(&dispatch_pending);
    let entered_sender = sender.clone();
    motion.connect_enter(move |_, _, _| {
        queue_hover_event(
            &entered_sender,
            key,
            &entered_latest,
            &entered_pending,
            true,
        );
    });
    let left_latest = Rc::clone(&latest_hovered);
    let left_pending = Rc::clone(&dispatch_pending);
    let left_sender = sender.clone();
    motion.connect_leave(move |_| {
        queue_hover_event(&left_sender, key, &left_latest, &left_pending, false);
    });
    root.add_controller(motion);
}

fn queue_hover_event(
    sender: &async_channel::Sender<crate::dbus::UiEvent>,
    key: NotificationKey,
    latest_hovered: &Rc<Cell<bool>>,
    dispatch_pending: &Rc<Cell<bool>>,
    hovered: bool,
) {
    // Keep only the newest pointer state while one bounded-channel send is waiting
    latest_hovered.set(hovered);
    if dispatch_pending.replace(true) {
        return;
    }

    let sender = sender.clone();
    let latest_hovered = Rc::clone(latest_hovered);
    let dispatch_pending = Rc::clone(dispatch_pending);
    glib::MainContext::default().spawn_local(async move {
        loop {
            let hovered = latest_hovered.get();
            if sender
                .send(crate::dbus::UiEvent::PopupHoverChanged(key, hovered))
                .await
                .is_err()
            {
                // A closed UI queue cannot accept a final state
                dispatch_pending.set(false);
                return;
            }
            if latest_hovered.get() == hovered {
                // No state changed while the bounded send was waiting
                dispatch_pending.set(false);
                return;
            }
        }
    });
}

fn build_card_root(view: &PopupEntryViewModel) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.add_css_class("unixnotis-popup-card");
    root.add_css_class(view.kind.css_class());
    root.add_css_class(view.trust.level.css_class());

    // The stack owns the outer width and its CSS padding
    // Cards fill the remaining allocation without requesting the outer width again
    root.set_halign(Align::Fill);
    root.set_hexpand(true);
    // New roots stay hidden until visibility logic decides otherwise
    root.set_visible(false);

    if view.critical {
        root.add_css_class(hooks::shared_state::CRITICAL);
    }
    set_class_state(
        &root,
        hooks::popup_card::HAS_SUMMARY,
        !view.title.trim().is_empty(),
    );
    set_class_state(&root, hooks::popup_card::HAS_BODY, view.body.is_some());
    set_class_state(
        &root,
        hooks::popup_card::HAS_ACTIONS,
        view.trust.reply == super::presentation::ReplyPresentation::Available
            || !view.primary_actions.is_empty()
            || !view.overflow_actions.is_empty(),
    );
    root
}

fn connect_close_action(
    close: &gtk::Button,
    notification: unixnotis_core::NotificationKey,
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
) {
    let command_tx = command_tx.clone();
    close.connect_clicked(move |_| {
        // Dismissal remains independent from application-owned action policy
        try_send_command(&command_tx, UiCommand::Dismiss(notification));
    });
}

fn set_class_state(root: &gtk::Box, class_name: &str, enabled: bool) {
    if enabled {
        // Skip duplicate adds so repeated rebuilds do not churn the class list
        if !root.has_css_class(class_name) {
            root.add_css_class(class_name);
        }
    } else if root.has_css_class(class_name) {
        // Only remove classes that are really present
        root.remove_css_class(class_name);
    }
}

#[cfg(test)]
#[path = "tests/build.rs"]
mod tests;
