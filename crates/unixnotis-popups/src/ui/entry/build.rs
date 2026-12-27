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
use super::actions::build_action_row;
use super::activation::connect_default_action;
use super::commands::try_send_command;
use super::layout::{build_popup_content, RenderedPopup};
use super::reply::{build_inline_reply, ReplyEditor};
use super::widgets::build_close_button;
use super::PopupVisibilityBinding;
use crate::dbus::UiCommand;
use unixnotis_ui::presentation::NotificationPresentation;

pub(in crate::ui) struct PopupEntry {
    // Keep the last payload so seed reconcile can detect real content changes
    pub(in crate::ui) notification: NotificationView,
    // Backlog entries carry no GTK state until they enter the visible stack
    pub(in crate::ui) widgets: Option<Box<PopupWidgets>>,
    // Timer internals stay centralized in the popup timeout module
    pub(in crate::ui) hide_timer: PopupHideTimer,
}

pub(in crate::ui) struct PopupWidgets {
    pub(in crate::ui) root: gtk::Box,
    pub(in crate::ui) rendered: RenderedPopup,
    pub(in crate::ui) revealer: gtk::Revealer,
    pub(in crate::ui) visibility: PopupVisibilityBinding,
    pub(in crate::ui) reply: Option<ReplyEditor>,
    pub(in crate::ui) icon_source_generation: u64,
}

impl PopupWidgets {
    pub(in crate::ui) fn report_materialization(
        &self,
        key: NotificationKey,
        window: &gtk::ApplicationWindow,
        tx: &tokio::sync::mpsc::Sender<UiCommand>,
    ) {
        try_send_command(tx, UiCommand::Materialized(key));
        // Reused revealers must still acknowledge each distinct generation once
        self.visibility.bind_generation(key);
        self.visibility
            .report_if_visible(&self.revealer, window, tx);
    }
}

impl PopupEntry {
    pub(in crate::ui) const fn queued(notification: NotificationView) -> Self {
        Self {
            notification,
            widgets: None,
            hide_timer: PopupHideTimer::new(),
        }
    }

    pub(in crate::ui) const fn is_materialized(&self) -> bool {
        self.widgets.is_some()
    }

    pub(in crate::ui) fn icons_changed(&self, generation: u64) -> bool {
        // A queued notification always uses current icons on first display
        self.widgets
            .as_ref()
            .is_some_and(|widgets| widgets.icon_source_generation != generation)
    }
}

impl UiState {
    pub(in crate::ui) fn build_popup_widgets(
        &mut self,
        notification: &NotificationView,
    ) -> PopupWidgets {
        let mut reply = None;
        let (root, rendered) = self.build_popup_root(notification, &mut reply);
        let (revealer, visibility) = self.build_popup_revealer(&root, notification);
        PopupWidgets {
            root,
            rendered,
            revealer,
            visibility,
            reply,
            icon_source_generation: self.icon_source_generation,
        }
    }

    pub(in crate::ui) fn build_popup_root(
        &mut self,
        notification: &NotificationView,
        reply: &mut Option<ReplyEditor>,
    ) -> (gtk::Box, RenderedPopup) {
        let view = NotificationPresentation::from_view(notification);
        let root = build_card_root(&view);
        if let Some(class) = notification.card.style_class() {
            root.add_css_class(&class);
        }
        let close = build_close_button();
        let mut rendered = build_popup_content(self, notification, &view);
        if rendered.has_image {
            root.add_css_class(hooks::popup_card::HAS_IMAGE);
        }
        let duration = popup_duration(
            self.config.panel.reduced_motion,
            notification
                .card
                .transition
                .unwrap_or(self.config.popups.transition),
            notification
                .card
                .transition_duration_ms
                .unwrap_or(self.config.popups.transition_duration_ms),
        );
        if let Some(editor) = reply {
            // Payload changes discard the editor before construction. Only presentation changed here
            if let Some(parent) = editor.root.parent().and_downcast::<gtk::Box>() {
                parent.remove(&editor.root);
            }
            editor.revealer.set_transition_duration(duration);
        } else {
            *reply = build_inline_reply(notification, &view, &self.command_tx, duration);
        }
        let actions = build_action_row(
            &self.command_tx,
            notification.key(),
            &view,
            self.config.popups.max_primary_actions,
        );
        // Plain cards use the grid directly so GTK measures only one content container
        let overlay = gtk::Overlay::new();
        if reply.is_none() && actions.is_none() {
            overlay.set_child(Some(&rendered.widget));
        } else {
            let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
            content.set_hexpand(true);
            content.append(&rendered.widget);
            if let Some(editor) = reply {
                content.append(&editor.root);
            }
            if let Some(actions) = actions {
                content.append(&actions);
            }
            overlay.set_child(Some(&content));
        }
        close.set_valign(gtk::Align::Start);
        close.set_margin_top(2);
        close.set_margin_end(2);
        overlay.add_overlay(&close);
        root.append(&overlay);

        connect_close_action(&close, rendered.key.clone(), &self.command_tx);
        connect_default_action(&root, notification.key(), &view, &self.command_tx);
        if let Some(sender) = self.popup_event_tx.as_ref() {
            rendered.hover = Some(connect_hover_events(&root, rendered.key.clone(), sender));
        }
        (root, rendered)
    }

    // Creation, config reload, and payload replacement share the same card composition
    pub(in crate::ui) fn configure_popup_revealer(
        &self,
        revealer: &gtk::Revealer,
        root: &gtk::Box,
        notification: &NotificationView,
    ) {
        configure_popup_transition(
            revealer,
            self.config.panel.reduced_motion,
            notification
                .card
                .transition
                .unwrap_or(self.config.popups.transition),
            notification
                .card
                .transition_duration_ms
                .unwrap_or(self.config.popups.transition_duration_ms),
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
        notification: &NotificationView,
    ) -> (gtk::Revealer, PopupVisibilityBinding) {
        // Revealers keep entry animations out of the popup list bookkeeping
        let revealer = gtk::Revealer::new();
        revealer.add_css_class("unixnotis-popup-revealer");
        self.configure_popup_revealer(&revealer, root, notification);
        // Visibility is driven centrally so only rows inside max_visible animate in
        revealer.set_reveal_child(false);

        // The stack owns the revealer. Its signal handlers must not keep the window alive
        let popup_window = self.popup_window.downgrade();
        let popup_stack = self.popup_stack.downgrade();
        let popup_input_region = self.popup_input_region.clone();
        let command_tx = self.command_tx.clone();
        let visibility = PopupVisibilityBinding::new(notification.key());
        revealer.connect_notify_local(Some("child-revealed"), {
            let reveal_window = popup_window.clone();
            let reveal_command_tx = command_tx.clone();
            let reveal_visibility = visibility.clone();
            move |revealer, _| {
                let (Some(popup_stack), Some(reveal_window)) =
                    (popup_stack.upgrade(), reveal_window.upgrade())
                else {
                    return;
                };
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
                if let Some(window) = popup_window.upgrade() {
                    visibility.report_if_visible(revealer, &window, &command_tx);
                }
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
    key: Rc<Cell<NotificationKey>>,
    sender: &async_channel::Sender<crate::dbus::UiEvent>,
) -> Rc<Cell<(NotificationKey, bool)>> {
    // One controller on the full card avoids enter/leave churn between child widgets
    let motion = gtk::EventControllerMotion::new();
    let latest_hovered = Rc::new(Cell::new((key.get(), false)));
    let entered_key = key.clone();
    let dispatch_pending = Rc::new(Cell::new(false));
    let entered_latest = Rc::clone(&latest_hovered);
    let entered_pending = Rc::clone(&dispatch_pending);
    let entered_sender = sender.clone();
    motion.connect_enter(move |_, _, _| {
        queue_hover_event(
            &entered_sender,
            entered_key.get(),
            &entered_latest,
            &entered_pending,
            true,
        );
    });
    let left_latest = Rc::clone(&latest_hovered);
    let left_pending = Rc::clone(&dispatch_pending);
    let left_sender = sender.clone();
    motion.connect_leave(move |_| {
        queue_hover_event(&left_sender, key.get(), &left_latest, &left_pending, false);
    });
    root.add_controller(motion);
    latest_hovered
}

fn queue_hover_event(
    sender: &async_channel::Sender<crate::dbus::UiEvent>,
    key: NotificationKey,
    latest_hovered: &Rc<Cell<(NotificationKey, bool)>>,
    dispatch_pending: &Rc<Cell<bool>>,
    hovered: bool,
) {
    // Keep only the newest pointer state while one bounded-channel send is waiting
    latest_hovered.set((key, hovered));
    if dispatch_pending.replace(true) {
        return;
    }

    let sender = sender.clone();
    let latest_hovered = Rc::clone(latest_hovered);
    let dispatch_pending = Rc::clone(dispatch_pending);
    glib::MainContext::default().spawn_local(async move {
        loop {
            let (key, hovered) = latest_hovered.get();
            if sender
                .send(crate::dbus::UiEvent::PopupHoverChanged(key, hovered))
                .await
                .is_err()
            {
                // A closed UI queue cannot accept a final state
                dispatch_pending.set(false);
                return;
            }
            if latest_hovered.get() == (key, hovered) {
                // No state changed while the bounded send was waiting
                dispatch_pending.set(false);
                return;
            }
        }
    });
}

fn build_card_root(view: &NotificationPresentation) -> gtk::Box {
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
    // A newly allocated root starts without any of the optional state classes
    root.add_css_class(hooks::popup_card::HAS_ICON);
    if !view.title.trim().is_empty() {
        root.add_css_class(hooks::popup_card::HAS_SUMMARY);
    }
    if view.body.is_some() {
        root.add_css_class(hooks::popup_card::HAS_BODY);
    }
    if view.trust.reply == unixnotis_ui::presentation::ReplyPresentation::Available
        || !view.actions.primary.is_empty()
        || !view.actions.overflow.is_empty()
    {
        root.add_css_class(hooks::popup_card::HAS_ACTIONS);
    }
    root
}

fn connect_close_action(
    close: &gtk::Button,
    notification: Rc<Cell<NotificationKey>>,
    command_tx: &tokio::sync::mpsc::Sender<UiCommand>,
) {
    let command_tx = command_tx.clone();
    close.connect_clicked(move |_| {
        // Dismissal remains independent from application-owned action policy
        try_send_command(&command_tx, UiCommand::Dismiss(notification.get()));
    });
}

#[cfg(test)]
#[path = "tests/build.rs"]
mod tests;
