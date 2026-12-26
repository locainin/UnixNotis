use std::collections::HashMap;

use super::{parse_border_width, parse_single_length, Edges};

#[test]
fn border_style_and_color_do_not_count_as_lengths() {
    let props = HashMap::new();
    assert_eq!(parse_border_width("solid 12px red", &props), Some(12.0));
    assert_eq!(parse_border_width("80% 1rem", &props), None);
    assert_eq!(parse_single_length("invalid 12px", &props), None);
}

#[test]
fn shorthand_preserves_each_side_in_css_order() {
    let props = HashMap::new();
    for (css, [top, right, bottom, left]) in [
        ("3px", [3.0; 4]),
        ("1px 4px", [1.0, 4.0, 1.0, 4.0]),
        ("1px 4px 7px", [1.0, 4.0, 7.0, 4.0]),
        ("1px 2px 3px 4px", [1.0, 2.0, 3.0, 4.0]),
        ("0 4px 0 8px", [0.0, 4.0, 0.0, 8.0]),
    ] {
        assert_eq!(
            Edges::parse(css, &props),
            Some(Edges {
                top,
                right,
                bottom,
                left
            }),
            "{css}"
        );
    }
}

#[test]
fn malformed_or_oversized_shorthands_fail_closed() {
    let props = HashMap::new();
    for css in ["", "1px 2px 3px 4px 5px", "var(unterminated", "2px 80%"] {
        assert!(Edges::parse(css, &props).is_none(), "{css}");
    }
}
