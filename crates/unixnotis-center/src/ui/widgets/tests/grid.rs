use super::flowbox_columns;

#[test]
fn columns_fit_gtk_limits() {
    for (columns, expected) in [(0, 1), (1, 1), (4, 4), (usize::MAX, u32::MAX)] {
        assert_eq!(flowbox_columns(columns), expected);
    }
}
