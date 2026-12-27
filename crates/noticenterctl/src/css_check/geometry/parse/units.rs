//! Resolve a CSS function, pixel length or unitless multiplier

use super::expression::{parse_length_expression, ResolvedCssValue};
use super::tokenize::{split_top_level_list, split_top_level_once};
use super::CssCustomProperties;

pub(super) fn parse_atomic_value(
    token: &str,
    properties: &CssCustomProperties,
    depth: usize,
) -> Option<ResolvedCssValue> {
    let token = token.trim();
    let Some((function, arguments)) = token.split_once('(') else {
        return parse_number(token);
    };
    let inner = arguments.strip_suffix(')')?.trim();
    let resolve = |value: &str| parse_length_expression(value, properties, depth + 1);
    match function {
        "calc" => resolve(inner),
        "var" => {
            let (name, fallback) = split_top_level_once(inner, ',').ok()?;
            let name = name.trim();
            if !name.starts_with("--") || name.len() == 2 {
                return None;
            }
            resolve(properties.get(name).map(String::as_str).or(fallback)?)
        }
        "min" | "max" => {
            // Reduce in one pass, stopping at the first unresolved or incompatible value
            let arguments = split_top_level_list(inner, ',').ok()?;
            let mut values = arguments.into_iter().map(resolve);
            let first = values.next()??;
            values.try_fold(first, |current, value| match function {
                "min" => current.min_with(value?),
                _ => current.max_with(value?),
            })
        }
        "clamp" => {
            let arguments = split_top_level_list(inner, ',').ok()?;
            let [lower, value, upper] = arguments.as_slice() else {
                return None;
            };
            resolve(value)?.clamp_between(resolve(lower)?, resolve(upper)?)
        }
        _ => None,
    }
}

fn parse_number(token: &str) -> Option<ResolvedCssValue> {
    // Relative units depend on layout inputs unavailable to the static checker
    if let Some((number, suffix)) = token.split_at_checked(token.len().saturating_sub(2)) {
        if suffix.eq_ignore_ascii_case("px") {
            return number.parse().ok().map(ResolvedCssValue::Length);
        }
    }
    token.parse().ok().map(ResolvedCssValue::Scalar)
}

#[cfg(test)]
#[path = "tests/units.rs"]
mod tests;
