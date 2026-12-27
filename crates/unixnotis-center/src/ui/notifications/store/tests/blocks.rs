use std::rc::Rc;

use gio::prelude::ListModelExt;

use super::{collapsed_stack_depth, common_prefix_suffix};
use crate::ui::notifications::item::{RowData, RowItem};
use crate::ui::notifications::model::types::RowKey;
use crate::ui::notifications::test_support as support;

#[test]
fn common_prefix_suffix_finds_stable_edges() {
    let group = Rc::<str>::from("terminal");
    let current = vec![
        RowKey::GroupHeader {
            group: group.clone(),
        },
        RowKey::Notification { id: 1 },
        RowKey::Notification { id: 2 },
        RowKey::Notification { id: 3 },
    ];
    let next = vec![
        RowKey::GroupHeader { group },
        RowKey::Notification { id: 9 },
        RowKey::Notification { id: 2 },
        RowKey::Notification { id: 3 },
    ];

    assert_eq!(common_prefix_suffix(&current, &next), (1, 2));
}

#[test]
fn common_prefix_suffix_handles_empty_inputs() {
    assert_eq!(common_prefix_suffix(&[], &[]), (0, 0));
    assert_eq!(
        common_prefix_suffix(&[], &[RowKey::Notification { id: 1 }]),
        (0, 0)
    );
}

#[test]
fn common_prefix_suffix_does_not_overlap_when_lists_are_equal() {
    let keys = vec![
        RowKey::Notification { id: 1 },
        RowKey::Notification { id: 2 },
    ];

    assert_eq!(common_prefix_suffix(&keys, &keys), (2, 0));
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
    let mut keys = Vec::new();
    list.append_group_block(&key, &mut items, &mut keys);

    assert_eq!(items.len(), 2);
    assert_eq!(
        keys,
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
    let mut keys = Vec::new();
    list.append_group_block(&key, &mut items, &mut keys);

    assert_eq!(items.len(), 2);
    assert_eq!(
        keys,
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
    let mut keys = Vec::new();
    list.append_group_block(&key, &mut items, &mut keys);

    assert_eq!(items.len(), 4);
    assert_eq!(
        keys,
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

#[gtk::test]
fn insert_and_remove_block_keep_store_and_keys_in_sync() {
    let mut list = support::make_list();
    let existing_items = vec![RowItem::new(RowData::default())];
    let existing_keys = vec![RowKey::Notification { id: 0 }];

    assert_eq!(list.insert_block(0, &existing_items, &existing_keys), 1);

    let items = vec![
        RowItem::new(RowData::default()),
        RowItem::new(RowData::default()),
    ];
    let keys = vec![
        RowKey::Notification { id: 1 },
        RowKey::Notification { id: 2 },
    ];

    assert_eq!(list.insert_block(1, &items, &keys), 2);
    assert_eq!(list.store.n_items(), 3);
    assert_eq!(
        list.current_keys,
        vec![
            RowKey::Notification { id: 0 },
            RowKey::Notification { id: 1 },
            RowKey::Notification { id: 2 },
        ]
    );
    list.remove_block(1, 1);

    assert_eq!(list.store.n_items(), 2);
    assert_eq!(
        list.current_keys,
        vec![
            RowKey::Notification { id: 0 },
            RowKey::Notification { id: 2 },
        ]
    );
}

#[gtk::test]
fn insert_block_noops_when_there_are_no_items() {
    let mut list = support::make_list();

    assert_eq!(list.insert_block(0, &[], &[]), 0);
    assert_eq!(list.store.n_items(), 0);
    assert!(list.current_keys.is_empty());
}
