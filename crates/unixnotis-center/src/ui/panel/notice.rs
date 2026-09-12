//! Dismissible panel notice construction

use gtk::prelude::*;
use unixnotis_core::css::hooks;

pub(super) const RELOAD_NOTICE_TRANSITION_MS: u32 = 160;

struct NoticeClasses {
    shell: &'static str,
    content: &'static str,
    text: &'static str,
    close: &'static str,
    close_label: &'static str,
    role: Option<gtk::AccessibleRole>,
}

pub(in crate::ui) struct PanelNoticeWidgets {
    pub(in crate::ui) revealer: gtk::Revealer,
    pub(in crate::ui) shell: gtk::Box,
    pub(in crate::ui) label: gtk::Label,
    pub(in crate::ui) close: gtk::Button,
}

pub(in crate::ui) fn build_reload_notice() -> PanelNoticeWidgets {
    build_notice(NoticeClasses {
        shell: hooks::panel_shell::RELOAD_NOTICE,
        content: hooks::panel_shell::RELOAD_NOTICE_CONTENT,
        text: hooks::panel_shell::RELOAD_NOTICE_TEXT,
        close: hooks::panel_shell::RELOAD_NOTICE_CLOSE,
        close_label: "Dismiss reload notice",
        role: None,
    })
}

pub(in crate::ui) fn build_action_notice() -> PanelNoticeWidgets {
    let notice = build_notice(NoticeClasses {
        shell: hooks::panel_shell::ACTION_NOTICE,
        content: hooks::panel_shell::ACTION_NOTICE_CONTENT,
        text: hooks::panel_shell::ACTION_NOTICE_TEXT,
        close: hooks::panel_shell::ACTION_NOTICE_CLOSE,
        close_label: "Dismiss action notice",
        role: Some(gtk::AccessibleRole::Alert),
    });
    // A hidden action notice must not reserve the panel's row spacing
    notice.revealer.set_visible(false);
    notice.revealer.connect_reveal_child_notify(|revealer| {
        revealer.set_visible(revealer.reveals_child());
    });
    notice
}

fn build_notice(classes: NoticeClasses) -> PanelNoticeWidgets {
    // The outer column keeps the status message independent from the panel contents
    let shell = gtk::Box::new(gtk::Orientation::Vertical, 0);
    shell.add_css_class(classes.shell);
    if let Some(role) = classes.role {
        shell.set_accessible_role(role);
    }
    shell.set_hexpand(true);

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    content.add_css_class(classes.content);

    // Wrapping prevents long parser errors from changing panel width
    let label = gtk::Label::new(None);
    label.add_css_class(classes.text);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_xalign(0.0);
    label.set_hexpand(true);

    // Dismissal hides the current notice without changing its source state
    let close = gtk::Button::from_icon_name("window-close-symbolic");
    close.add_css_class(classes.close);
    close.set_tooltip_text(Some(classes.close_label));
    close.update_property(&[gtk::accessible::Property::Label(classes.close_label)]);
    close.set_valign(gtk::Align::Start);

    content.append(&label);
    content.append(&close);
    shell.append(&content);

    // A short vertical transition keeps the header position stable
    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    revealer.set_transition_duration(RELOAD_NOTICE_TRANSITION_MS);
    revealer.set_reveal_child(false);
    revealer.set_child(Some(&shell));

    let hidden_revealer = revealer.clone();
    close.connect_clicked(move |_| hidden_revealer.set_reveal_child(false));

    PanelNoticeWidgets {
        revealer,
        shell,
        label,
        close,
    }
}

#[cfg(test)]
#[path = "tests/notice.rs"]
mod tests;
