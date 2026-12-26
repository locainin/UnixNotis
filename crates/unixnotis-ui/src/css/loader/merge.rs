//! CSS override merge policy

pub(super) fn merge_css_with_overrides(
    mut contents: String,
    is_default: bool,
    overrides: &str,
) -> String {
    if overrides.trim().is_empty() {
        return contents;
    }

    // User overrides are appended to untouched defaults and prepended to user-edited files
    if is_default {
        contents.push('\n');
        contents.push_str(overrides);
        contents
    } else {
        format!("{overrides}\n{contents}")
    }
}

#[cfg(test)]
#[path = "tests/merge.rs"]
mod tests;
