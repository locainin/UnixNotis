use gio::prelude::ListModelExt;
use gtk::prelude::Cast;
use gtk::prelude::CastNone;
use gtk::prelude::WidgetExt;
use std::rc::Rc;

use crate::ui::notifications::item::RowData;
use crate::ui::notifications::model::types::GroupRange;
use crate::ui::notifications::test_support as support;
use crate::ui::notifications::test_support::RowKey;

use super::{intern_key_is_live, merge_adjacent_ranges, should_rebuild_from_scratch};

fn empty_overlay_text(list: &crate::ui::notifications::NotificationList) -> String {
    list.empty_overlay
        .first_child()
        .expect("empty overlay should contain a label")
        .downcast::<gtk::Label>()
        .expect("empty overlay child should be a label")
        .text()
        .to_string()
}

#[gtk::test]
fn request_rebuild_marks_list_dirty() {
    let mut list = support::make_list();
    assert!(!list.needs_rebuild());

    list.request_rebuild();

    assert!(list.needs_rebuild());
}

#[test]
fn rebuild_from_scratch_policy_covers_empty_store_and_missing_ranges() {
    assert!(should_rebuild_from_scratch(0, 0));
    assert!(should_rebuild_from_scratch(0, 2));
    assert!(should_rebuild_from_scratch(3, 0));
    assert!(!should_rebuild_from_scratch(3, 2));
}

#[test]
fn intern_key_liveness_requires_a_reference_outside_the_intern_set() {
    let stale = Rc::<str>::from("stale");
    assert!(!intern_key_is_live(&stale));

    let live = Rc::<str>::from("live");
    let _external = live.clone();
    assert!(intern_key_is_live(&live));
}

#[test]
fn merge_adjacent_ranges_combines_only_touching_ranges() {
    let merged = merge_adjacent_ranges(vec![
        GroupRange { start: 6, len: 1 },
        GroupRange { start: 0, len: 3 },
        GroupRange { start: 3, len: 2 },
        GroupRange { start: 8, len: 1 },
    ]);

    assert_eq!(merged.len(), 3);
    assert_eq!(merged[0].start, 0);
    assert_eq!(merged[0].len, 5);
    assert_eq!(merged[1].start, 6);
    assert_eq!(merged[1].len, 1);
    assert_eq!(merged[2].start, 8);
    assert_eq!(merged[2].len, 1);
}

#[gtk::test]
fn flush_rebuild_noops_when_list_is_clean() {
    let mut list = support::make_list();
    list.flush_rebuild();

    assert!(!list.needs_rebuild());
    assert_eq!(list.store.n_items(), 0);
}

#[gtk::test]
fn flush_rebuild_builds_seeded_rows_and_hides_empty_overlay() {
    let mut list = support::make_list();
    list.seed(vec![support::notification(1, "Terminal")], Vec::new());

    list.flush_rebuild();

    assert!(!list.needs_rebuild());
    assert_eq!(list.store.n_items(), 2);
    assert!(!list.empty_overlay.get_visible());
}

#[gtk::test]
fn flush_rebuild_filters_existing_list_with_minimal_middle_splice() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(1, "Terminal"),
            support::notification(2, "Browser"),
        ],
        Vec::new(),
    );
    list.flush_rebuild();
    let browser = list.entries.get(&2).expect("browser").app_key.clone();
    assert_eq!(list.store.n_items(), 4);

    assert!(list.set_filter_query("browser"));
    list.flush_rebuild();

    assert_eq!(list.store.n_items(), 2);
    assert_eq!(
        support::rendered_rows(&list),
        vec![
            RowKey::GroupHeader {
                group: browser.clone()
            },
            RowKey::Notification { id: 2 },
        ]
    );
    assert_eq!(list.group_ranges[&browser].start, 0);
    assert_eq!(list.group_ranges[&browser].len, 2);
}

#[gtk::test]
fn empty_overlay_distinguishes_no_matches_from_an_empty_notification_store() {
    let mut list = support::make_list();
    list.seed(vec![support::notification(1, "Terminal")], Vec::new());
    list.flush_rebuild();

    assert!(list.set_filter_query("missing"));
    list.flush_rebuild();

    assert!(list.empty_overlay.get_visible());
    assert_eq!(empty_overlay_text(&list), "No matching notifications");

    assert!(list.set_filter_query(""));
    list.flush_rebuild();

    assert!(!list.empty_overlay.get_visible());
    assert_eq!(empty_overlay_text(&list), "No notifications");
}

#[gtk::test]
fn empty_overlay_keeps_normal_copy_when_searching_an_empty_store() {
    let mut list = support::make_list();

    assert!(list.set_filter_query("missing"));
    list.flush_rebuild();

    assert!(list.empty_overlay.get_visible());
    assert_eq!(empty_overlay_text(&list), "No notifications");
}

#[gtk::test]
fn flush_rebuild_rebuilds_from_nonempty_store_when_ranges_are_missing() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(3, "Editor"),
            support::notification(2, "Browser"),
            support::notification(1, "Terminal"),
        ],
        Vec::new(),
    );
    list.flush_rebuild();
    let terminal = list.entries.get(&1).expect("terminal").app_key.clone();
    let browser = list.entries.get(&2).expect("browser").app_key.clone();
    let editor = list.entries.get(&3).expect("editor").app_key.clone();
    list.interned.insert(Rc::from("stale"));

    list.remove_entry(2);
    list.group_ranges.clear();
    list.request_rebuild();
    list.flush_rebuild();

    assert_eq!(list.store.n_items(), 4);
    assert_eq!(
        support::rendered_rows(&list),
        vec![
            RowKey::GroupHeader {
                group: editor.clone()
            },
            RowKey::Notification { id: 3 },
            RowKey::GroupHeader {
                group: terminal.clone()
            },
            RowKey::Notification { id: 1 },
        ]
    );
    assert!(!list.group_ranges.contains_key(&browser));
    assert_eq!(list.group_ranges[&editor].start, 0);
    assert_eq!(list.group_ranges[&terminal].start, 2);
    assert_eq!(list.group_ranges[&terminal].len, 2);
    assert!(!list.interned.iter().any(|key| key.as_ref() == "stale"));
}

#[gtk::test]
fn flush_rebuild_applies_dirty_group_span_changes_incrementally() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(3, "Browser"),
            support::notification(2, "Terminal"),
            support::notification(1, "Terminal"),
        ],
        Vec::new(),
    );
    list.flush_rebuild();
    let terminal = list.entries.get(&2).expect("terminal").app_key.clone();
    let browser = list.entries.get(&3).expect("browser").app_key.clone();

    list.toggle_group(terminal.as_ref());
    list.flush_rebuild();

    assert_eq!(list.store.n_items(), 5);
    assert_eq!(
        support::rendered_rows(&list),
        vec![
            RowKey::GroupHeader {
                group: browser.clone()
            },
            RowKey::Notification { id: 3 },
            RowKey::GroupHeader {
                group: terminal.clone()
            },
            RowKey::Notification { id: 2 },
            RowKey::Notification { id: 1 },
        ]
    );
    assert_eq!(list.group_ranges[&browser].start, 0);
    assert_eq!(list.group_ranges[&browser].len, 2);
    assert_eq!(list.group_ranges[&terminal].start, 2);
    assert_eq!(list.group_ranges[&terminal].len, 3);
}

#[gtk::test]
fn flush_rebuild_refreshes_dirty_group_even_when_span_is_stable() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(1, "Terminal"),
            support::notification(2, "Terminal"),
        ],
        Vec::new(),
    );
    list.flush_rebuild();
    let terminal = list.entries.get(&1).expect("terminal").app_key.clone();
    let view = list.entries.get(&1).expect("terminal").view.clone();
    let header = list.group_headers.get(&terminal).expect("header").clone();
    header.update(RowData::group_header(
        terminal.clone(),
        99,
        false,
        view,
        Default::default(),
    ));

    list.dirty_groups.insert(terminal.clone());
    list.request_rebuild();
    list.flush_rebuild();

    assert_eq!(list.store.n_items(), 2);
    assert_eq!(header.data().count, 2);
    assert_eq!(list.group_ranges[&terminal].start, 0);
    assert_eq!(list.group_ranges[&terminal].len, 2);
}

#[gtk::test]
fn flush_rebuild_places_multiple_pending_dirty_groups_before_kept_group() {
    let mut list = support::make_list();
    list.seed(vec![support::notification(1, "Terminal")], Vec::new());
    list.flush_rebuild();

    list.add_or_update_active(true, support::notification(2, "Browser"));
    list.add_or_update_active(true, support::notification(3, "Editor"));
    list.flush_rebuild();

    let terminal = list.entries.get(&1).expect("terminal").app_key.clone();
    let browser = list.entries.get(&2).expect("browser").app_key.clone();
    let editor = list.entries.get(&3).expect("editor").app_key.clone();
    assert_eq!(list.store.n_items(), 6);
    assert_eq!(list.group_ranges[&editor].start, 0);
    assert_eq!(list.group_ranges[&browser].start, 2);
    assert_eq!(list.group_ranges[&terminal].start, 4);
}

#[gtk::test]
fn flush_rebuild_removes_empty_dirty_group_and_keeps_following_ranges_valid() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(2, "Browser"),
            support::notification(1, "Terminal"),
        ],
        Vec::new(),
    );
    list.flush_rebuild();
    let terminal = list.entries.get(&1).expect("terminal").app_key.clone();
    let browser = list.entries.get(&2).expect("browser").app_key.clone();

    list.remove_entry(2);
    list.dirty_groups.insert(browser.clone());
    list.request_rebuild();
    list.flush_rebuild();

    assert_eq!(list.store.n_items(), 2);
    assert_eq!(
        support::rendered_rows(&list),
        vec![
            RowKey::GroupHeader {
                group: terminal.clone()
            },
            RowKey::Notification { id: 1 },
        ]
    );
    assert!(!list.group_ranges.contains_key(&browser));
    assert_eq!(list.group_ranges[&terminal].start, 0);
    assert_eq!(list.group_ranges[&terminal].len, 2);
}

#[gtk::test]
fn flush_rebuild_restores_missing_range_with_full_rebuild_fallback() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(2, "Browser"),
            support::notification(1, "Terminal"),
        ],
        Vec::new(),
    );
    list.flush_rebuild();
    let terminal = list.entries.get(&1).expect("terminal").app_key.clone();
    let browser = list.entries.get(&2).expect("browser").app_key.clone();
    list.group_ranges.remove(&terminal);

    list.request_rebuild();
    list.flush_rebuild();

    assert_eq!(list.store.n_items(), 4);
    assert_eq!(list.group_ranges[&browser].start, 0);
    assert_eq!(list.group_ranges[&terminal].start, 2);
}

#[gtk::test]
fn flush_rebuild_restores_store_length_with_full_rebuild_fallback() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(1, "Terminal"),
            support::notification(2, "Browser"),
        ],
        Vec::new(),
    );
    list.flush_rebuild();
    list.store.remove(0);

    list.request_rebuild();
    list.flush_rebuild();

    assert_eq!(list.store.n_items(), 4);
}

#[gtk::test]
fn flush_rebuild_batches_new_dirty_groups_before_kept_groups() {
    let mut list = support::make_list();
    list.seed(vec![support::notification(1, "Terminal")], Vec::new());
    list.flush_rebuild();

    list.add_or_update_active(true, support::notification(2, "Browser"));
    list.flush_rebuild();

    let browser = list.entries.get(&2).expect("browser").app_key.clone();
    let terminal = list.entries.get(&1).expect("terminal").app_key.clone();
    assert_eq!(list.store.n_items(), 4);
    assert_eq!(
        support::rendered_rows(&list),
        vec![
            RowKey::GroupHeader {
                group: browser.clone()
            },
            RowKey::Notification { id: 2 },
            RowKey::GroupHeader {
                group: terminal.clone()
            },
            RowKey::Notification { id: 1 },
        ]
    );
    assert_eq!(list.group_ranges[&browser].start, 0);
    assert_eq!(list.group_ranges[&terminal].start, 2);
}

#[gtk::test]
fn filtered_group_order_uses_first_occurrence_even_when_hidden() {
    let mut list = support::make_list();
    let mut browser = support::notification(2, "Browser");
    browser.summary = "match".into();
    let mut older = support::notification(1, "Terminal");
    older.summary = "match".into();
    list.seed(
        vec![support::notification(3, "Terminal"), browser],
        vec![
            older,
            support::notification(4, "Chat"),
            support::notification(5, "Chat"),
        ],
    );
    list.set_filter_query("match");
    list.flush_rebuild();

    assert_eq!(
        support::rendered_rows(&list)[1],
        RowKey::Notification { id: 1 }
    );
    assert_eq!(
        support::rendered_rows(&list)[3],
        RowKey::Notification { id: 2 }
    );
    assert_eq!(list.store.n_items(), 4);

    // Replace the matching row while the other group keeps its span
    let mut replacement = support::notification(2, "Browser");
    replacement.generation = 6;
    list.add_or_update_active(true, replacement);
    list.flush_rebuild();
    assert_eq!(list.store.n_items(), 2);
    assert_eq!(
        support::rendered_rows(&list)[1],
        RowKey::Notification { id: 1 }
    );
    assert_eq!(list.group_ranges["test:terminal"].start, 0);
}

#[gtk::test]
fn removing_last_group_drops_expansion() {
    let mut list = support::make_list();
    list.seed(vec![support::notification(1, "Terminal")], Vec::new());
    list.toggle_group("test:terminal");
    list.flush_rebuild();
    list.apply_limits(0);
    list.mark_closed(
        list.entries[&1].view.key(),
        unixnotis_core::CloseReason::Expired,
    );
    list.flush_rebuild();

    assert!(list.group_expanded.is_empty());
    assert!(list.group_headers.is_empty());
}

#[gtk::test]
fn disjoint_expansions_preserve_middle_group_and_following_ranges() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(1, "Terminal"),
            support::notification(2, "Browser"),
            support::notification(3, "Mail"),
            support::notification(4, "Chat"),
        ],
        vec![
            support::notification(5, "Terminal"),
            support::notification(6, "Mail"),
        ],
    );
    list.flush_rebuild();
    let middle = list.store.item(2).expect("browser header");
    list.toggle_group("test:terminal");
    list.toggle_group("test:mail");
    list.flush_rebuild();

    assert_eq!(list.group_ranges["test:browser"].start, 3);
    assert_eq!(list.store.item(3), Some(middle));
    assert_eq!(list.group_ranges["test:mail"].start, 5);
    assert_eq!(
        support::rendered_rows(&list)[7],
        RowKey::Notification { id: 6 }
    );
    assert_eq!(list.group_ranges["test:chat"].start, 8);

    list.toggle_group("test:browser");
    list.toggle_group("test:mail");
    list.flush_rebuild();
    assert_eq!(list.group_ranges["test:chat"].start, 7);
    assert_eq!(
        support::rendered_rows(&list)[8],
        RowKey::Notification { id: 4 }
    );
}

fn layout_config(options: &str) -> crate::ui::notifications::NotificationListConfig {
    let mut config = support::list_config();
    config.notification_layout =
        unixnotis_core::Config::parse(&format!("[panel.notification_layout]\n{options}"))
            .expect("parse layout")
            .panel
            .notification_layout;
    config
}

#[gtk::test]
fn flat_layout_preserves_arrival_order_identity_and_filtering() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(4, "Mail"),
            support::notification(3, "Chat"),
            support::notification(2, "Mail"),
        ],
        vec![support::notification(1, "Chat")],
    );
    list.flush_rebuild();
    list.apply_config(&layout_config("grouping = 'flat'"));
    list.flush_rebuild();
    assert_eq!(
        support::rendered_rows(&list),
        [4, 3, 2, 1].map(|id| RowKey::Notification { id })
    );
    for entry in list.entries.values() {
        let row = entry.item.data();
        assert!(!row.group_owns_identity());
        assert!(!row.collapsed_group_preview);
        assert_eq!(row.stack_depth, 0);
    }
    assert!(!list.entries[&1].item.data().is_active);
    list.toggle_group("test:mail");
    assert!(!list.needs_rebuild());
    let mut replacement = support::notification(4, "Mail");
    replacement.generation += 1;
    list.add_or_update_active(true, replacement);
    list.flush_rebuild();
    assert!(!list.entries[&4].item.data().group_owns_identity());
    list.set_filter_query("Chat");
    list.flush_rebuild();
    assert_eq!(
        support::rendered_rows(&list),
        [3, 1].map(|id| RowKey::Notification { id })
    );
    list.apply_config(&support::list_config());
    list.flush_rebuild();
    assert!(list.entries[&3].item.data().group_owns_identity());
    assert_eq!(list.group_headers["test:chat"].data().count, 2);
    assert_eq!(list.store.n_items(), 2);
}

#[gtk::test]
fn grouping_defaults_and_manual_choices_survive_live_edits() {
    let mut list = support::make_list();
    list.seed(
        (1..=3)
            .map(|id| support::notification(id, "Mail"))
            .collect(),
        vec![],
    );
    list.apply_config(&layout_config("grouping = 'expanded'"));
    list.flush_rebuild();
    assert_eq!(list.store.n_items(), 4);
    list.toggle_group("test:mail");
    list.apply_config(&layout_config("grouping = 'expanded'\nstack_layers = 1"));
    list.flush_rebuild();
    assert_eq!(list.store.n_items(), 2);
    assert_eq!(list.entries[&1].item.data().stack_depth, 1);
    let mut replacement = support::notification(1, "Mail");
    replacement.generation = 4;
    list.add_or_update_active(true, replacement);
    assert_eq!(list.entries[&1].item.data().stack_depth, 1);
    list.apply_config(&layout_config("stack_layers = 0"));
    list.flush_rebuild();
    let row = list.entries[&1].item.data();
    assert!(row.collapsed_group_preview);
    assert_eq!(row.stack_depth, 0);
    list.toggle_group("test:mail");
    list.flush_rebuild();
    assert_eq!(list.store.n_items(), 4);
}

#[gtk::test]
fn delayed_toggle_for_removed_group_is_ignored() {
    let mut list = support::make_list();
    list.toggle_group("gone");
    assert!(!list.needs_rebuild());
    assert!(list.interned.is_empty());
}

#[gtk::test]
fn switching_group_defaults_updates_the_attached_header() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(2, "Mail"),
            support::notification(1, "Mail"),
        ],
        vec![],
    );
    list.flush_rebuild();
    list.apply_config(&layout_config("grouping = 'expanded'"));
    list.flush_rebuild();
    let header = list
        .store
        .item(0)
        .and_downcast::<crate::ui::notifications::item::RowItem>()
        .expect("visible header");
    assert!(header.data().expanded);
    assert_eq!(header, list.group_headers["test:mail"]);
}

#[gtk::test]
fn flat_list_rebinds_reused_ids_in_the_same_frame() {
    let mut list = support::make_list();
    list.apply_config(&layout_config("grouping = 'flat'"));
    let note = support::notification(3, "Mail");
    let key = note.key();
    list.seed(vec![note], vec![]);
    list.flush_rebuild();
    list.mark_closed(key, unixnotis_core::CloseReason::DismissedByUser);
    let mut new = support::notification(3, "Chat");
    new.generation += 1;
    list.add_or_update_active(true, new);
    list.flush_rebuild();
    let card = list
        .store
        .item(0)
        .and_downcast::<crate::ui::notifications::item::RowItem>()
        .expect("visible card");
    assert_eq!(card, list.entries[&3].item);
    assert_eq!(card.data().notification.expect("new card").app_name, "Chat");
}
