use super::{FilterQuery, GroupRange};

#[test]
fn filter_query_equality_includes_ascii_mode() {
    let ascii = FilterQuery {
        text: "term".into(),
        ascii_only: true,
    };
    let unicode = FilterQuery {
        text: "term".into(),
        ascii_only: false,
    };

    assert_ne!(ascii, unicode);
}

#[test]
fn group_range_copy_preserves_span() {
    let range = GroupRange { start: 4, len: 2 };
    let copied = range;

    assert_eq!(copied.start, 4);
    assert_eq!(copied.len, 2);
}
