use gtk::prelude::*;
use unixnotis_core::css::hooks;

use super::{build_action_notice, build_reload_notice};

#[gtk::test]
fn reload_notice_starts_hidden_and_dismiss_button_hides_it() {
    let notice = build_reload_notice();

    assert!(!notice.revealer.reveals_child());
    assert!(notice
        .shell
        .has_css_class(hooks::panel_shell::RELOAD_NOTICE));
    assert!(notice
        .label
        .has_css_class(hooks::panel_shell::RELOAD_NOTICE_TEXT));
    assert!(notice.close.get_visible());

    notice.revealer.set_reveal_child(true);
    notice.close.emit_clicked();
    assert!(!notice.revealer.reveals_child());
}

#[gtk::test]
fn action_notice_uses_its_own_style_and_dismissal_label() {
    let notice = build_action_notice();

    assert!(!notice.revealer.reveals_child());
    assert!(!notice.revealer.is_visible());
    assert_eq!(notice.shell.accessible_role(), gtk::AccessibleRole::Alert);
    assert!(notice
        .shell
        .has_css_class(unixnotis_core::css::hooks::panel_shell::ACTION_NOTICE));
    assert!(notice
        .label
        .has_css_class(unixnotis_core::css::hooks::panel_shell::ACTION_NOTICE_TEXT));
    assert_eq!(
        notice.close.tooltip_text().as_deref(),
        Some("Dismiss action notice")
    );

    notice.revealer.set_reveal_child(true);
    assert!(notice.revealer.is_visible());
    notice.close.emit_clicked();
    assert!(!notice.revealer.reveals_child());
    assert!(!notice.revealer.is_visible());
}
