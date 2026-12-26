//! CSS declaration, selector, and compatibility lint rules

mod directives;
mod scan;
mod values;

pub(super) use scan::lint_css_contents_with_properties;

#[cfg(test)]
#[path = "tests/runner.rs"]
mod tests;

#[derive(Debug)]
pub(in crate::css_check) struct CssCheckLintFinding {
    // Lint can point at the source when the scanner has a stable offset
    pub(in crate::css_check) line: Option<usize>,
    pub(in crate::css_check) column: Option<usize>,
    pub(in crate::css_check) message: String,
}

#[cfg(test)]
#[path = "tests/support.rs"]
pub(in crate::css_check) mod test_support;
