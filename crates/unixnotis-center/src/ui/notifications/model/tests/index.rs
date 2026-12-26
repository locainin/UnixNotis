use crate::ui::notifications::test_support as support;

#[gtk::test]
fn removal_only_drops_the_last_members_group() {
    let mut list = support::make_list();
    list.seed(
        vec![
            support::notification(3, "Terminal"),
            support::notification(2, "Browser"),
            support::notification(1, "Terminal"),
        ],
        vec![support::notification(4, "Terminal")],
    );
    let terminal = list.entries[&3].app_key.clone();
    let browser = list.entries[&2].app_key.clone();
    list.remove_entry(1);
    list.remove_entry(2);
    list.remove_entry(2);
    assert_eq!(list.grouped_cache[&terminal], [3, 4]);
    assert!(!list.grouped_cache.contains_key(&browser));
    list.clear_for_disconnect();
    assert!(list.grouped_cache.is_empty());
}
