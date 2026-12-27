use gtk::prelude::*;
use unixnotis_core::Action;
use unixnotis_ui::presentation::NotificationPresentation;

use super::connect_default_action;
use crate::dbus::UiCommand;
use crate::ui::entry::support::notification;

#[gtk::test]
fn default_action_dispatches_the_bound_generation_with_or_without_a_label() {
    for label in ["Open", ""] {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let (tx, mut rx) = tokio::sync::mpsc::channel(2);
        let mut view = notification();
        view.actions.push(Action {
            key: "default".into(),
            label: label.into(),
        });
        let model = NotificationPresentation::from_view_at(&view, 1_000);

        connect_default_action(&root, view.key(), &model, &tx);
        let controllers = root.observe_controllers();
        assert_eq!(controllers.n_items(), 2);
        assert!(root.is_focusable());
        assert_eq!(root.accessible_role(), gtk::AccessibleRole::Button);

        // Exercise the actual signal handler and command channel on a plain card
        let gesture = (0..controllers.n_items())
            .find_map(|i| controllers.item(i).and_downcast::<gtk::GestureClick>())
            .expect("default gesture");
        gesture.emit_by_name::<()>("released", &[&1i32, &0.0f64, &0.0f64]);
        assert!(matches!(
            rx.try_recv(),
            Ok(UiCommand::InvokeAction { notification, action_key, confirmed: false })
                if notification == view.key() && action_key == "default"
        ));
        assert!(rx.try_recv().is_err());
    }
}

#[gtk::test]
fn nondefault_action_leaves_the_card_read_only() {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let (tx, _rx) = tokio::sync::mpsc::channel(1);
    let mut view = notification();
    view.actions.push(Action {
        key: "details".into(),
        label: "Details".into(),
    });
    let model = NotificationPresentation::from_view_at(&view, 1_000);
    connect_default_action(&root, view.key(), &model, &tx);
    assert_eq!(root.observe_controllers().n_items(), 0);
}
