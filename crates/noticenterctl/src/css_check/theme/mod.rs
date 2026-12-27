//! Active theme target discovery and path sanity checks for css-check

mod collect;
mod model;
mod paths;

pub(super) use collect::{check_assets, collect_css_check_inputs_from};

#[cfg(test)]
mod tests;
