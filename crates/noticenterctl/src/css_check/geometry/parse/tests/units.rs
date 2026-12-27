use std::collections::HashMap;

use super::{parse_atomic_value, ResolvedCssValue};

#[test]
fn atomic_values_distinguish_pixel_lengths_from_scalars() {
    let properties = HashMap::new();

    assert_eq!(
        parse_atomic_value("12PX", &properties, 0),
        Some(ResolvedCssValue::Length(12.0))
    );
    assert_eq!(
        parse_atomic_value("2.5", &properties, 0),
        Some(ResolvedCssValue::Scalar(2.5))
    );
}

#[test]
fn atomic_values_reject_percentages_and_unknown_units() {
    let properties = HashMap::new();

    for value in ["", "80%", "1rem", "unknown"] {
        assert!(
            parse_atomic_value(value, &properties, 0).is_none(),
            "{value}"
        );
    }
}

#[test]
fn custom_property_resolution_prefers_the_defined_value() {
    let properties = HashMap::from([("--width".to_string(), "calc(10px + 2px)".to_string())]);

    assert_eq!(
        parse_atomic_value("var(--width, 30px)", &properties, 0),
        Some(ResolvedCssValue::Length(12.0))
    );
}

#[test]
fn custom_property_resolution_uses_a_nested_fallback() {
    let properties = HashMap::new();

    assert_eq!(
        parse_atomic_value("var(--missing, max(12px, 18px))", &properties, 0),
        Some(ResolvedCssValue::Length(18.0))
    );
}

#[test]
fn custom_property_resolution_rejects_missing_or_malformed_fallbacks() {
    let properties = HashMap::new();

    for expression in ["var(--missing)", "var(--missing, 12px", "var()"] {
        assert!(
            parse_atomic_value(expression, &properties, 0).is_none(),
            "{expression}"
        );
    }
}

#[test]
fn comparison_functions_resolve_nested_length_arguments() {
    let properties = HashMap::new();

    assert_eq!(
        parse_atomic_value("min(12px, 8px)", &properties, 0),
        Some(ResolvedCssValue::Length(8.0))
    );
    assert_eq!(
        parse_atomic_value("max(12px, 8px)", &properties, 0),
        Some(ResolvedCssValue::Length(12.0))
    );
    assert_eq!(
        parse_atomic_value("clamp(4px, max(12px, 14px), 20px)", &properties, 0),
        Some(ResolvedCssValue::Length(14.0))
    );
}

#[test]
fn comparison_functions_reject_missing_or_mixed_arguments() {
    let properties = HashMap::new();

    for expression in [
        "min()",
        "max(1px, 2)",
        "clamp(1px, 2px)",
        "clamp(1px, 2, 3px)",
    ] {
        assert!(
            parse_atomic_value(expression, &properties, 0).is_none(),
            "{expression}"
        );
    }
}
