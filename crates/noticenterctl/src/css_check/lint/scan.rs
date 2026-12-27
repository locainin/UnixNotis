use std::collections::HashMap;

use super::super::geometry::CssCustomPropertyScopes;
use super::super::parse::{
    next_css_block_with_offsets, normalize_selector, parse_css_declarations_with_offsets,
    should_recurse_at_rule, split_selectors, strip_css_comments,
};
use super::directives::DuplicateSelectorAllowlist;
use super::values::{
    line_column_for_offset, should_suppress_duplicate_property_warning, web_length_value_warning,
};
use super::CssCheckLintFinding;

struct CssLintContext<'a> {
    // Shared source data stays together while recursive at-rules adjust only their offsets
    source_contents: &'a str,
    custom_properties: &'a CssCustomPropertyScopes,
    duplicate_selector_allowlist: &'a DuplicateSelectorAllowlist,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct LintOptions {
    pub(super) honor_suppressions: bool,
}

impl Default for LintOptions {
    fn default() -> Self {
        Self {
            honor_suppressions: true,
        }
    }
}

pub(in crate::css_check) fn lint_css_contents_with_properties(
    contents: &str,
    custom_properties: &CssCustomPropertyScopes,
) -> Vec<CssCheckLintFinding> {
    lint_css_contents_with_options(contents, custom_properties, LintOptions::default())
}

pub(super) fn lint_css_contents_with_options(
    contents: &str,
    custom_properties: &CssCustomPropertyScopes,
    options: LintOptions,
) -> Vec<CssCheckLintFinding> {
    // One collection keeps source order stable across color and rule diagnostics
    let mut warnings = Vec::new();
    let duplicate_selector_allowlist = if options.honor_suppressions {
        DuplicateSelectorAllowlist::from_source(contents)
    } else {
        DuplicateSelectorAllowlist::default()
    };

    // Strip comments first so block scanning stays honest
    let stripped = strip_css_comments(contents);

    // Repeated color names usually mean an accidental override
    let mut color_defs: HashMap<String, usize> = HashMap::new();
    let mut offset = 0usize;
    for segment in stripped.split_inclusive('\n') {
        // Running offsets stay correct even when the same line text appears more than once
        let line = segment.strip_suffix('\n').unwrap_or(segment);
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("@define-color") {
            // GTK color definitions use the first token after the directive as their key
            if let Some(name) = rest.split_whitespace().next() {
                let count = color_defs.entry(name.to_string()).or_insert(0);
                *count += 1;
                if *count > 1 {
                    // Report the later definition because that is the value GTK keeps
                    let trimmed_start = line.len().saturating_sub(trimmed.len());
                    let (lint_line, lint_column) =
                        line_column_for_offset(&stripped, offset + trimmed_start);
                    warnings.push(CssCheckLintFinding {
                        line: Some(lint_line),
                        column: Some(lint_column),
                        message: format!(
                            "duplicate @define-color '{name}' (later definition overrides earlier)"
                        ),
                    });
                }
            }
        }
        offset += segment.len();
    }

    // Selector repeats matter across the whole file
    let mut selector_seen: HashMap<String, usize> = HashMap::new();
    let lint_context = CssLintContext {
        source_contents: &stripped,
        custom_properties,
        duplicate_selector_allowlist: &duplicate_selector_allowlist,
    };
    lint_css_block(
        &stripped,
        0,
        None,
        &lint_context,
        &mut selector_seen,
        &mut warnings,
    );
    warnings
}

#[cfg(test)]
#[path = "tests/scan.rs"]
mod tests;

fn lint_css_block(
    contents: &str,
    base_offset: usize,
    at_rule_context: Option<String>,
    lint_context: &CssLintContext<'_>,
    selector_seen: &mut HashMap<String, usize>,
    warnings: &mut Vec<CssCheckLintFinding>,
) {
    // Nested blocks reuse the full file text so line math stays absolute
    let mut cursor = 0usize;
    let bytes = contents.as_bytes();
    while let Some(css_block) = next_css_block_with_offsets(bytes, cursor) {
        // Advance before branch handling so malformed or ignored blocks cannot stall scanning
        cursor = css_block.next;
        let selector = normalize_selector(&css_block.selector);
        if selector.is_empty() {
            continue;
        }

        if selector.starts_with('@') {
            // Only selector-bearing at-rules contain declarations this linter understands
            if should_recurse_at_rule(&selector) {
                // At-rules still matter because duplicate selectors and bad layout values can
                // hide inside the nested block
                let nested_context = match at_rule_context.as_ref() {
                    Some(parent) => format!("{parent} {selector}"),
                    None => selector.clone(),
                };
                // Keep the at-rule in the warning so the scope still makes sense
                lint_css_block(
                    &css_block.block,
                    base_offset + css_block.block_start,
                    Some(nested_context),
                    lint_context,
                    selector_seen,
                    warnings,
                );
            }
            continue;
        }

        // Grouped selectors still need one warning per real selector
        for (selector_part, selector_offset) in selector_part_locations(&css_block.selector) {
            if selector_part.is_empty() {
                continue;
            }
            let key = match at_rule_context.as_ref() {
                // At-rule scope is part of identity so media variants are not false duplicates
                Some(prefix) => format!("{prefix}::{selector_part}"),
                None => selector_part.clone(),
            };
            let count = selector_seen.entry(key).or_insert(0);
            *count += 1;
            let selector_source_offset = base_offset + css_block.selector_start + selector_offset;
            if *count > 1
                && !lint_context
                    .duplicate_selector_allowlist
                    .contains(selector_source_offset)
            {
                // Point to the repeated selector rather than the opening block delimiter
                let context_note = at_rule_context
                    .as_ref()
                    .map(|ctx| format!(" within {ctx}"))
                    .unwrap_or_default();
                let (lint_line, lint_column) =
                    line_column_for_offset(lint_context.source_contents, selector_source_offset);
                warnings.push(CssCheckLintFinding {
                    line: Some(lint_line),
                    column: Some(lint_column),
                    message: format!(
                        "duplicate selector '{selector_part}'{context_note} (later rules override earlier)"
                    ),
                });
            }
        }

        warnings.extend(lint_css_properties(
            lint_context.source_contents,
            &selector,
            &css_block.block,
            base_offset + css_block.block_start,
            at_rule_context.as_deref(),
            lint_context.custom_properties,
        ));
    }
}

fn lint_css_properties(
    contents: &str,
    selector: &str,
    block: &str,
    block_start: usize,
    context: Option<&str>,
    custom_properties: &CssCustomPropertyScopes,
) -> Vec<CssCheckLintFinding> {
    let mut warnings = Vec::new();
    let mut seen: HashMap<String, String> = HashMap::new();
    for declaration in parse_css_declarations_with_offsets(block) {
        // Property offsets are relative to the block, so the block start gets added back here
        let prop = declaration.name;
        let value = declaration.value;
        let (lint_line, lint_column) =
            line_column_for_offset(contents, block_start + declaration.start);
        if let Some(previous_value) = seen.get(&prop) {
            // Modern fallback pairs can repeat a property intentionally and are filtered below
            let context_note = context
                .map(|ctx| format!(" within {ctx}"))
                .unwrap_or_default();
            if !should_suppress_duplicate_property_warning(
                &prop,
                previous_value,
                &value,
                selector,
                custom_properties,
            ) {
                warnings.push(CssCheckLintFinding {
                    line: Some(lint_line),
                    column: Some(lint_column),
                    message: format!(
                        "duplicate property '{prop}' in selector '{selector}'{context_note} (later value overrides earlier)"
                    ),
                });
            }
        }
        // The later declaration is what GTK keeps, so the duplicate check needs the same rule
        seen.insert(prop.clone(), value.clone());

        if let Some(message) =
            web_length_value_warning(&prop, &value, selector, context, custom_properties)
        {
            // Web-only or unresolved lengths often parse differently in GTK CSS
            warnings.push(CssCheckLintFinding {
                line: Some(lint_line),
                column: Some(lint_column),
                message,
            });
        }
    }
    warnings
}

fn selector_part_locations(selector: &str) -> Vec<(String, usize)> {
    // Keep normalized text together with its original byte position for precise diagnostics
    let mut parts = Vec::new();
    let mut search_start = 0usize;
    for raw_part in split_selectors(selector) {
        let normalized = normalize_selector(&raw_part);
        if normalized.is_empty() {
            continue;
        }

        let offset = selector[search_start..]
            .find(raw_part.as_str())
            .map_or(search_start, |index| search_start + index);
        // Search resumes after the current match so repeated selectors still get the right offset
        search_start = offset + raw_part.len();
        parts.push((normalized, offset));
    }
    parts
}
