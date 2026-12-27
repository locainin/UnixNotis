//! Geometry-aware CSS linting, parsing, and panel budget modeling

mod model;
mod parse;
mod stock;
#[cfg(test)]
#[path = "tests/support.rs"]
pub(in crate::css_check::geometry) mod test_support;
#[cfg(test)]
mod tests;

pub(super) use model::GeometryModel;
pub(super) use parse::collect_geometry_from_contents_with_properties;
pub(super) use parse::{
    can_model_horizontal_size_value, collect_custom_property_scopes, CssCustomPropertyScopes,
};
