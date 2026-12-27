use unixnotis_core::{Action, NotificationImage};

use super::*;
use crate::ui::notifications::test_support as support;

fn make_view(is_transient: bool) -> NotificationView {
    NotificationView {
        id: 7,
        generation: 7,
        app_name: "Test".to_string(),
        attribution: unixnotis_core::NotificationAttribution {
            display_name: "Test".to_string(),
            group_key: "test:Test".to_string(),
            ..unixnotis_core::NotificationAttribution::default()
        },
        summary: "summary".to_string(),
        body: "body".to_string(),
        actions: vec![Action {
            key: "default".to_string(),
            label: "Open".to_string(),
        }],
        inline_reply: unixnotis_core::InlineReply::default(),
        inline_reply_policy: unixnotis_core::InlineReplyPolicy::Allow,
        urgency: 1,
        category: String::new(),
        is_transient,
        received_at_unix_seconds: 0,
        image: NotificationImage::default(),
        card: unixnotis_core::NotificationCard::default(),
        popup_decision: unixnotis_core::PopupDecisionRecord::default(),
        popup_hide_after_ms: 0,
    }
}

fn view(id: u32, app_name: &str, is_transient: bool) -> NotificationView {
    NotificationView {
        id,
        generation: u64::from(id),
        app_name: app_name.to_string(),
        attribution: unixnotis_core::NotificationAttribution {
            display_name: app_name.to_string(),
            group_key: format!("test:{app_name}"),
            ..unixnotis_core::NotificationAttribution::default()
        },
        summary: format!("summary {id}"),
        body: format!("body {id}"),
        actions: Vec::new(),
        inline_reply: unixnotis_core::InlineReply::default(),
        inline_reply_policy: unixnotis_core::InlineReplyPolicy::Allow,
        urgency: 1,
        category: String::new(),
        is_transient,
        received_at_unix_seconds: 0,
        image: NotificationImage::default(),
        card: unixnotis_core::NotificationCard::default(),
        popup_decision: unixnotis_core::PopupDecisionRecord::default(),
        popup_hide_after_ms: 0,
    }
}

fn notification_key(id: u32) -> NotificationKey {
    NotificationKey {
        id,
        generation: u64::from(id),
    }
}

#[test]
fn transient_rows_follow_config_when_closed() {
    assert!(!should_archive_entry(
        &make_view(true),
        CloseReason::Expired,
        false
    ));
    assert!(should_archive_entry(
        &make_view(true),
        CloseReason::Expired,
        true
    ));
}

#[test]
fn user_dismiss_never_archives_locally() {
    assert!(!should_archive_entry(
        &make_view(false),
        CloseReason::DismissedByUser,
        true
    ));
    assert!(!should_archive_entry(
        &make_view(true),
        CloseReason::DismissedByUser,
        true
    ));
}

#[gtk::test]
fn add_or_update_new_active_notification_updates_storage_and_requests_rebuild() {
    let mut list = support::make_list();

    list.add_or_update_active(true, view(1, "Terminal", false));

    let key = list.entries.get(&1).expect("entry").app_key.clone();
    assert_eq!(
        list.active_order.iter().copied().collect::<Vec<_>>(),
        vec![1]
    );
    assert!(list.history_order.is_empty());
    assert_eq!(list.grouped_cache[&key], vec![1]);
    assert!(list.dirty_groups.contains(&key));
    assert!(list.needs_rebuild());
}

#[gtk::test]
fn add_or_update_existing_front_active_row_uses_in_place_fast_path() {
    let mut list = support::make_list();
    list.seed(vec![view(1, "Terminal", false)], Vec::new());
    list.flush_rebuild();
    let key = list.entries.get(&1).expect("entry").app_key.clone();
    let mut updated = view(1, "Terminal", false);
    updated.generation += 1;
    updated.summary = "changed".to_string();

    list.add_or_update_active(true, updated);

    assert!(!list.needs_rebuild());
    assert!(list.dirty_groups.is_empty());
    assert_eq!(list.grouped_cache[&key], vec![1]);
    let row = list.entries.get(&1).expect("entry").item.data();
    assert_eq!(
        row.notification.expect("notification").summary.as_str(),
        "changed"
    );
}

#[gtk::test]
fn add_or_update_existing_active_row_moves_non_front_id_to_front() {
    let mut list = support::make_list();
    list.seed(
        vec![view(2, "Browser", false), view(1, "Terminal", false)],
        Vec::new(),
    );
    list.flush_rebuild();

    list.add_or_update_active(
        true,
        NotificationView {
            generation: 3,
            ..view(1, "Terminal", false)
        },
    );

    let key = list.entries.get(&1).expect("entry").app_key.clone();
    assert_eq!(
        list.active_order.iter().copied().collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(list.grouped_cache[&key].first().copied(), Some(1));
    assert!(list.dirty_groups.contains(&key));
    assert!(list.needs_rebuild());
}

#[gtk::test]
fn add_or_update_history_row_promoted_to_active_moves_between_indices() {
    let mut list = support::make_list();
    list.seed(Vec::new(), vec![view(1, "Terminal", false)]);
    list.flush_rebuild();

    list.add_or_update_active(
        true,
        NotificationView {
            generation: 2,
            ..view(1, "Terminal", false)
        },
    );

    let key = list.entries.get(&1).expect("entry").app_key.clone();
    assert_eq!(
        list.active_order.iter().copied().collect::<Vec<_>>(),
        vec![1]
    );
    assert!(list.history_order.is_empty());
    assert_eq!(list.grouped_cache[&key], vec![1]);
}

#[gtk::test]
fn add_or_update_app_name_change_reindexes_old_and_new_groups() {
    let mut list = support::make_list();
    list.seed(vec![view(1, "Terminal", false)], Vec::new());
    list.flush_rebuild();
    let old_key = list.entries.get(&1).expect("entry").app_key.clone();

    list.add_or_update_active(
        true,
        NotificationView {
            generation: 2,
            ..view(1, "Browser", false)
        },
    );

    let new_key = list.entries.get(&1).expect("entry").app_key.clone();
    assert_ne!(old_key.as_ref(), new_key.as_ref());
    assert!(!list.grouped_cache.contains_key(&old_key));
    assert_eq!(list.grouped_cache[&new_key], vec![1]);
    assert!(list.dirty_groups.contains(&old_key));
    assert!(list.dirty_groups.contains(&new_key));
}

#[gtk::test]
fn front_count_requires_a_current_group_range() {
    let mut list = support::make_list();
    list.seed(
        vec![view(1, "Terminal", false), view(2, "Terminal", false)],
        Vec::new(),
    );
    list.flush_rebuild();
    let key = list.entries.get(&1).expect("entry").app_key.clone();

    assert_eq!(list.visible_front_count(&key), Some(2));

    list.group_ranges.get_mut(&key).expect("range").len = 99;
    assert_eq!(list.visible_front_count(&key), None);

    list.group_ranges.remove(&key);
    assert_eq!(list.visible_front_count(&key), None);
}

#[gtk::test]
fn mark_closed_dismissed_row_removes_entry_and_marks_group_dirty() {
    let mut list = support::make_list();
    list.seed(vec![view(1, "Terminal", false)], Vec::new());
    list.flush_rebuild();
    let key = list.entries.get(&1).expect("entry").app_key.clone();

    list.mark_closed(notification_key(1), CloseReason::DismissedByUser);

    assert!(!list.entries.contains_key(&1));
    assert!(list.active_order.is_empty());
    assert!(!list.grouped_cache.contains_key(&key));
    assert!(list.dirty_groups.contains(&key));
    assert!(list.needs_rebuild());
}

#[gtk::test]
fn mark_closed_expired_row_archives_to_history_when_policy_allows_it() {
    let mut list = support::make_list();
    list.seed(vec![view(1, "Terminal", false)], Vec::new());
    list.flush_rebuild();
    let key = list.entries.get(&1).expect("entry").app_key.clone();

    list.mark_closed(notification_key(1), CloseReason::Expired);

    assert!(list.active_order.is_empty());
    assert_eq!(
        list.history_order.iter().copied().collect::<Vec<_>>(),
        vec![1]
    );
    assert_eq!(list.grouped_cache[&key], vec![1]);
    assert!(list.dirty_groups.contains(&key));
}

#[gtk::test]
fn reordered_update_cannot_replace_a_newer_row_generation() {
    let mut list = support::make_list();
    let mut newest = view(1, "Terminal", false);
    newest.generation = 3;
    list.seed(vec![newest], Vec::new());
    let mut stale = view(1, "Terminal", false);
    stale.generation = 2;
    stale.summary = "stale payload".to_string();

    list.add_or_update_active(true, stale);

    let current = &list.entries.get(&1).expect("current row").view;
    assert_eq!(current.generation, 3);
    assert_ne!(current.summary, "stale payload");
}

#[gtk::test]
fn reordered_close_cannot_remove_or_archive_a_newer_row_generation() {
    let mut list = support::make_list();
    let mut replacement = view(1, "Terminal", false);
    replacement.generation = 3;
    list.seed(vec![replacement], Vec::new());

    list.mark_closed(
        NotificationKey {
            id: 1,
            generation: 2,
        },
        CloseReason::Expired,
    );

    assert!(list.entries.get(&1).expect("replacement row").is_active);
    assert_eq!(list.active_order.iter().copied().collect::<Vec<_>>(), [1]);
    assert!(list.history_order.is_empty());
}

#[gtk::test]
fn group_order_survives_close_reopen_and_reassignment() {
    let mut list = support::make_list();
    list.seed(
        vec![
            view(4, "Terminal", false),
            view(3, "Terminal", false),
            view(2, "Browser", false),
        ],
        vec![view(1, "Terminal", false)],
    );
    let terminal = list.entries[&4].app_key.clone();
    let browser = list.entries[&2].app_key.clone();
    list.mark_closed(notification_key(4), CloseReason::Expired);
    assert_eq!(list.grouped_cache[&terminal], [3, 4, 1]);
    list.add_or_update_active(
        true,
        NotificationView {
            generation: 5,
            ..view(1, "Terminal", false)
        },
    );
    assert_eq!(list.grouped_cache[&terminal], [1, 3, 4]);
    list.add_or_update_active(
        true,
        NotificationView {
            generation: 6,
            ..view(3, "Browser", false)
        },
    );
    assert_eq!(list.grouped_cache[&terminal], [1, 4]);
    assert_eq!(list.grouped_cache[&browser], [3, 2]);
}

#[gtk::test]
fn replacement_refreshes_the_timestamp_used_for_relative_age() {
    let mut list = support::make_list();
    let mut first = view(3, "Mail", false);
    first.received_at_unix_seconds = 12;
    list.seed(vec![first.clone()], vec![]);
    list.flush_rebuild();
    first.generation += 1;
    first.received_at_unix_seconds = 89;
    list.add_or_update_active(true, first);
    assert_eq!(
        list.entries[&3].item.data().presentation.received_at_ms,
        89_000
    );
}

#[gtk::test]
fn repeated_expiration_preserves_history_order() {
    let mut list = support::make_list();
    list.seed(vec![], vec![view(2, "Mail", false), view(1, "Mail", false)]);
    list.flush_rebuild();
    list.mark_closed(notification_key(1), CloseReason::Expired);
    assert_eq!(list.history_order, [2, 1]);
    assert!(!list.needs_rebuild());
}

#[gtk::test]
fn replayed_signal_keeps_the_seeded_order() {
    let mut list = support::make_list();
    let earlier = view(1, "Mail", false);
    list.seed(vec![view(2, "Chat", false), earlier.clone()], vec![]);
    list.flush_rebuild();
    list.add_or_update_active(true, earlier);
    assert_eq!(list.active_order, [2, 1]);
    assert!(!list.needs_rebuild());
}

#[gtk::test]
fn replayed_signal_cannot_reopen_an_archived_generation() {
    let mut list = support::make_list();
    let message = view(1, "Mail", false);
    list.seed(vec![message.clone()], vec![]);
    list.mark_closed(message.key(), CloseReason::Expired);
    list.flush_rebuild();
    list.add_or_update_active(true, message);
    assert_eq!(list.history_order, [1]);
    assert!(!list.entries[&1].is_active);
    assert!(!list.needs_rebuild());
}

#[gtk::test]
fn filtered_front_replacement_only_rebuilds_for_membership_changes() {
    let mut list = support::make_list();
    list.seed(
        vec![
            view(3, "Editor", false),
            view(2, "Editor", false),
            view(1, "Editor", false),
        ],
        vec![],
    );
    list.set_filter_query("summary 3");
    list.flush_rebuild();
    let mut next = view(3, "Editor", false);
    next.generation += 1;
    next.body = "changed".into();
    assert!(list.add_or_update_active(true, next.clone()));
    assert!(!list.needs_rebuild());
    let data = list.entries[&3].item.data();
    assert!(!data.collapsed_group_preview);
    assert_eq!(data.notification.expect("visible").body, "changed");
    next.generation += 1;
    next.summary.clear();
    assert!(list.add_or_update_active(true, next.clone()));
    assert!(list.needs_rebuild());
    list.flush_rebuild();
    assert_eq!(list.notification_counts().matching, 0);
    next.generation += 1;
    next.summary = "summary 3".into();
    list.add_or_update_active(true, next);
    assert!(list.needs_rebuild());
}

#[gtk::test]
fn time_slice_keeps_hidden_updates_out_of_the_list() {
    let mut list = support::make_list();
    let mut item = view(1, "Builder", false);
    item.received_at_unix_seconds = 5;
    list.seed(vec![item.clone()], vec![]);
    list.set_time_slice(Some(10..20));
    list.flush_rebuild();
    for (time, rebuild, matches) in [(9, false, 0), (10, true, 1), (19, false, 1), (20, true, 0)] {
        item.generation += 1;
        item.received_at_unix_seconds = time;
        assert!(list.add_or_update_active(true, item.clone()));
        assert_eq!(list.needs_rebuild(), rebuild);
        list.flush_rebuild();
        assert_eq!(list.notification_counts().matching, matches);
    }
}
