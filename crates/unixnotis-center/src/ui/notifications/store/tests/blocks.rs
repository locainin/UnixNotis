use std::rc::Rc;

use super::{collapsed_stack_depth, common_prefix_suffix};
use crate::ui::notifications::item::{RowData, RowItem};
use crate::ui::notifications::test_support as support;
use crate::ui::notifications::test_support::RowKey;

#[gtk::test]
fn splice_edges_use_object_identity_and_never_overlap() {
    let current = gio::ListStore::new::<RowItem>();
    let mut rows = (0..4)
        .map(|_| RowItem::new(RowData::default()))
        .collect::<Vec<_>>();
    assert_eq!(common_prefix_suffix(&current, &rows), (0, 0));
    current.splice(0, 0, &rows);
    assert_eq!(common_prefix_suffix(&current, &rows), (4, 0));
    rows[1] = RowItem::new(RowData::default());
    assert_eq!(common_prefix_suffix(&current, &rows), (1, 2));
    rows.remove(1);
    assert_eq!(common_prefix_suffix(&current, &rows), (1, 2));
}

#[gtk::test]
fn append_group_block_collapses_group_to_header_and_top_notification() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(3, "Terminal"),
            support::notification(2, "Terminal"),
            support::notification(1, "Terminal"),
        ],
        Vec::new(),
    );
    let key = list.entries.get(&3).expect("entry").app_key.clone();
    let mut items = Vec::new();
    list.append_group_block(&key, &mut items);

    assert_eq!(items.len(), 2);
    assert_eq!(
        items.iter().map(RowKey::from).collect::<Vec<_>>(),
        vec![
            RowKey::GroupHeader { group: key.clone() },
            RowKey::Notification { id: 3 }
        ]
    );
    let header = items[0].data();
    assert_eq!(header.count, 3);
    assert!(!header.expanded);
    let visible = items[1].data();
    assert!(visible.collapsed_group_preview);
    assert_eq!(visible.stack_depth, 2);
    assert!(!visible.expanded);
}

#[gtk::test]
fn append_group_block_keeps_single_notification_outside_collapsed_group_preview() {
    let mut list = support::make_list();
    list.seed(vec![support::notification(1, "Terminal")], Vec::new());
    let key = list.entries.get(&1).expect("entry").app_key.clone();
    let mut items = Vec::new();
    list.append_group_block(&key, &mut items);

    assert_eq!(items.len(), 2);
    assert_eq!(
        items.iter().map(RowKey::from).collect::<Vec<_>>(),
        vec![
            RowKey::GroupHeader { group: key.clone() },
            RowKey::Notification { id: 1 },
        ]
    );
    assert_eq!(items[0].data().count, 1);
    let visible = items[1].data();
    assert!(!visible.collapsed_group_preview);
    assert_eq!(visible.stack_depth, 0);
}

#[gtk::test]
fn append_group_block_expands_group_to_all_notifications() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(3, "Terminal"),
            support::notification(2, "Terminal"),
            support::notification(1, "Terminal"),
        ],
        Vec::new(),
    );
    let key = list.entries.get(&3).expect("entry").app_key.clone();
    list.group_expanded.insert(key.clone(), true);
    let mut items = Vec::new();
    list.append_group_block(&key, &mut items);

    assert_eq!(items.len(), 4);
    assert_eq!(
        items.iter().map(RowKey::from).collect::<Vec<_>>(),
        vec![
            RowKey::GroupHeader { group: key.clone() },
            RowKey::Notification { id: 3 },
            RowKey::Notification { id: 2 },
            RowKey::Notification { id: 1 },
        ]
    );
    for item in items.iter().skip(1) {
        let data = item.data();
        assert!(!data.collapsed_group_preview);
        assert!(data.expanded);
        assert_eq!(data.stack_depth, 0);
    }
}

#[test]
fn collapsed_stack_depth_caps_at_two_and_clears_when_expanded() {
    assert_eq!(collapsed_stack_depth(1, false), 0);
    assert_eq!(collapsed_stack_depth(2, false), 1);
    assert_eq!(collapsed_stack_depth(4, false), 2);
    assert_eq!(collapsed_stack_depth(4, true), 0);
}

#[gtk::test]
fn group_block_len_counts_header_and_visible_rows() {
    let mut list = support::make_list();
    let key = Rc::<str>::from("terminal");
    let ids = vec![1, 2, 3];

    assert_eq!(list.group_block_len(&key, &ids), 2);

    list.group_expanded.insert(key.clone(), true);
    assert_eq!(list.group_block_len(&key, &ids), 4);
}
