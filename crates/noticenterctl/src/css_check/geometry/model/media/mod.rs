//! Media-specific geometry math and card-height heuristics for css-check
//!
//! Splits shell modeling, width math, height math, and tests into focused files

mod height;
mod helpers;
mod shell;
mod width;

#[cfg(test)]
#[path = "tests/cases.rs"]
mod tests;
