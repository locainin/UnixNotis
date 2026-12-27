//! CSS token, selector, custom-property, and geometry scanning

mod custom_properties;
mod edges;
mod expression;
mod scan;
mod selectors;
mod tokenize;
mod units;

pub(in crate::css_check) use custom_properties::CssCustomPropertyScopes;
pub(super) use edges::{parse_border_width, parse_single_length, Edges};
pub(in crate::css_check) use scan::collect_geometry_from_contents_with_properties;
pub(in crate::css_check::geometry) use scan::CssCustomProperties;
pub(in crate::css_check) use scan::{
    can_model_horizontal_size_value, collect_custom_property_scopes,
};

#[cfg(test)]
#[path = "tests/scan.rs"]
mod tests;
