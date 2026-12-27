pub(super) fn max_optional_heights<const N: usize>(heights: [Option<i64>; N]) -> Option<i64> {
    // Optional rows appear and disappear by shell mode, so the tallest visible one wins
    heights.into_iter().flatten().max()
}

pub(super) fn append_vertical(
    first: impl Into<Option<i64>>,
    second: impl Into<Option<i64>>,
    spacing_px: i64,
) -> Option<i64> {
    // Vertical append is used for shell bands that stack one after another
    match (first.into(), second.into()) {
        (Some(first), Some(second)) => Some(first + spacing_px + second),
        (Some(first), None) => Some(first),
        (None, Some(second)) => Some(second),
        (None, None) => None,
    }
}

pub(super) fn stack_visible_heights(heights: &[Option<i64>], spacing_px: i64) -> i64 {
    // Text rows share one spacing rule and ignore rows that are hidden
    let mut total_px = 0;
    for (visible, height) in heights.iter().flatten().enumerate() {
        if visible > 0 {
            total_px += spacing_px;
        }
        total_px += *height;
    }
    total_px
}
