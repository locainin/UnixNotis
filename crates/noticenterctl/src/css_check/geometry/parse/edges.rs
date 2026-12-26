//! Box shorthand and single-length entry points for geometry checks

use super::expression::parse_length_expression;
use super::tokenize::split_css_value_tokens;
use super::CssCustomProperties;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::css_check::geometry) struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Edges {
    pub const fn uniform(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub fn parse(value: &str, properties: &CssCustomProperties) -> Option<Self> {
        let tokens = split_css_value_tokens(value).ok()?;
        // Reject the whole shorthand when a side is unknown, preserving edge positions
        if !(1..=4).contains(&tokens.len()) {
            return None;
        }
        let mut values = tokens
            .into_iter()
            .map(|token| parse_single_length(token, properties));
        let top = values.next()??;
        let right = values.next().unwrap_or(Some(top))?;
        let bottom = values.next().unwrap_or(Some(top))?;
        let left = values.next().unwrap_or(Some(right))?;
        Some(Self {
            top,
            right,
            bottom,
            left,
        })
    }
}

pub(in crate::css_check::geometry) fn parse_single_length(
    value: &str,
    properties: &CssCustomProperties,
) -> Option<f32> {
    parse_length_expression(value, properties, 0)?.into_length()
}

pub(in crate::css_check::geometry) fn parse_border_width(
    value: &str,
    properties: &CssCustomProperties,
) -> Option<f32> {
    // Only border shorthands may combine a width with style and color tokens
    split_css_value_tokens(value)
        .ok()?
        .into_iter()
        .find_map(|token| parse_single_length(token, properties))
}

#[cfg(test)]
#[path = "tests/edges.rs"]
mod tests;
