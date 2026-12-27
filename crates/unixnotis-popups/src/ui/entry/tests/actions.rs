use super::build_action_row;
use crate::dbus::UiCommand;
use crate::ui::entry::support::notification;
use gtk::prelude::*;
use unixnotis_core::{Action, AttributionReason, NotificationAttribution};
use unixnotis_ui::presentation::NotificationPresentation;

#[gtk::test]
fn action_row_dispatches_the_prepared_action_identity() {
    let (command_tx, mut command_rx) = tokio::sync::mpsc::channel(1);
    let mut notification = notification();
    notification.actions.push(Action {
        key: "open".into(),
        label: "Open".into(),
    });
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    let row = build_action_row(&command_tx, notification.key(), &view, 2).expect("action row");
    let button = row
        .first_child()
        .and_downcast::<gtk::Button>()
        .expect("action button");

    button.emit_clicked();

    match command_rx.try_recv().expect("queued action command") {
        UiCommand::InvokeAction {
            notification,
            action_key,
            confirmed,
        } => {
            assert_eq!(notification.id, 41);
            assert_eq!(notification.generation, 3);
            assert_eq!(action_key, "open");
            assert!(!confirmed, "allowed actions should not claim confirmation");
        }
        command => panic!("unexpected command: {command:?}"),
    }
}

#[gtk::test]
fn confirmable_popup_action_requires_two_clicks_before_dispatch() {
    let (command_tx, mut command_rx) = tokio::sync::mpsc::channel(1);
    let mut notification = notification();
    notification.attribution = NotificationAttribution::associated(
        "Example Chat",
        "Example Chat",
        "org.example.Chat",
        "org.example.Chat",
        unixnotis_core::IdentityAssurance::SystemAssociated,
        unixnotis_core::InteractionPolicies::NATIVE_COMPATIBILITY,
        AttributionReason::ExactSystemExecutable,
        "protected executable association",
        "associated:system-app:org.example.Chat".to_string(),
    );
    notification.actions.push(Action {
        key: "archive".to_string(),
        label: "Archive".to_string(),
    });
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    let row = build_action_row(&command_tx, notification.key(), &view, 2).expect("action row");
    let button = row
        .first_child()
        .and_downcast::<gtk::Button>()
        .expect("confirmable action button");

    button.emit_clicked();
    assert_eq!(button.label().as_deref(), Some("Confirm Archive"));
    assert!(
        command_rx.try_recv().is_err(),
        "first click must not invoke a confirmable action"
    );

    std::thread::sleep(std::time::Duration::from_millis(400));
    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }

    button.emit_clicked();
    assert!(matches!(
        command_rx.try_recv(),
        Ok(UiCommand::InvokeAction {
            notification,
            action_key,
            confirmed: true,
        }) if notification.id == 41
            && notification.generation == 3
            && action_key == "archive"
    ));

    button.emit_clicked();
    assert_eq!(button.label().as_deref(), Some("Confirm Archive"));
    assert!(
        command_rx.try_recv().is_err(),
        "third click must re-arm rather than dispatching"
    );
}

#[gtk::test]
fn dropping_overflow_menu_releases_command_sender() {
    let (command_tx, command_rx) = tokio::sync::mpsc::channel(1);
    let notification = notification_with_actions();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    let row = build_action_row(&command_tx, notification.key(), &view, 2).expect("action row");
    let menu = row
        .last_child()
        .and_downcast::<gtk::MenuButton>()
        .expect("overflow menu");

    assert_eq!(menu.icon_name().as_deref(), Some("view-more-symbolic"));
    assert!(menu.popover().is_some());
    drop(command_tx);
    drop(menu);
    drop(row);
    assert!(command_rx.is_closed());
}

#[gtk::test]
fn configured_primary_action_limit_moves_extra_actions_to_overflow() {
    let (command_tx, mut command_rx) = tokio::sync::mpsc::channel(1);
    let notification = notification_with_actions();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    let row =
        build_action_row(&command_tx, notification.key(), &view, 1).expect("configured action row");

    assert!(row
        .first_child()
        .is_some_and(|child| { child.downcast_ref::<gtk::Button>().is_some() }));
    assert!(row
        .last_child()
        .is_some_and(|child| { child.downcast_ref::<gtk::MenuButton>().is_some() }));
    let menu = row
        .last_child()
        .and_downcast::<gtk::MenuButton>()
        .expect("configured overflow menu");
    let list = menu
        .popover()
        .and_then(|popover| popover.child())
        .and_downcast::<gtk::Box>()
        .expect("configured overflow actions");
    assert_eq!(list.observe_children().n_items(), 3);

    let expanded =
        build_action_row(&command_tx, notification.key(), &view, 3).expect("expanded action row");
    assert_eq!(expanded.observe_children().n_items(), 4);
    let expanded_menu = expanded
        .last_child()
        .and_downcast::<gtk::MenuButton>()
        .expect("expanded overflow menu");
    let expanded_list = expanded_menu
        .popover()
        .and_then(|popover| popover.child())
        .and_downcast::<gtk::Box>()
        .expect("expanded overflow actions");
    assert_eq!(expanded_list.observe_children().n_items(), 1);
    let promoted = expanded_menu
        .prev_sibling()
        .and_downcast::<gtk::Button>()
        .expect("third direct action");
    promoted.emit_clicked();
    assert!(
        matches!(command_rx.try_recv(), Ok(UiCommand::InvokeAction { action_key, confirmed: false, .. }) if action_key == "archive"),
        "a promoted action must retain its original dispatch key and policy"
    );

    let menu_only =
        build_action_row(&command_tx, notification.key(), &view, 0).expect("menu-only row");
    assert_eq!(menu_only.observe_children().n_items(), 1);
    assert!(menu_only
        .first_child()
        .is_some_and(|child| child.is::<gtk::MenuButton>()));
    let all_direct =
        build_action_row(&command_tx, notification.key(), &view, 4).expect("all-direct row");
    assert_eq!(all_direct.observe_children().n_items(), 4);
    assert!(all_direct
        .last_child()
        .is_some_and(|child| child.is::<gtk::Button>()));
}

#[gtk::test]
fn empty_action_model_does_not_build_an_action_row() {
    let (command_tx, _command_rx) = tokio::sync::mpsc::channel(1);
    let notification = notification();
    let view = NotificationPresentation::from_view_at(&notification, 1_000);
    assert!(build_action_row(&command_tx, notification.key(), &view, 2).is_none());
}

fn notification_with_actions() -> unixnotis_core::NotificationView {
    let mut view = notification();
    view.actions = [
        ("default", "Open"),
        ("folder", "Open folder"),
        ("archive", "Archive"),
        ("mute", "Mute"),
    ]
    .into_iter()
    .map(|(key, label)| Action {
        key: key.into(),
        label: label.into(),
    })
    .collect();
    view
}
