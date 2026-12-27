//! CSS provider loading with explicit fallback outcomes

use std::io;
use std::path::Path;

use tracing::warn;
use unixnotis_core::{filesystem::read_regular_file_bounded, MAX_CSS_FILE_BYTES};

use super::merge::merge_css_with_overrides;
use super::model::CssFileLoadResult;
use super::tokens::ensure_base_tokens;
use super::urls::rebase_relative_css_asset_urls;

/// Load CSS into a provider, applying overrides and falling back to defaults
pub fn load_provider_with_overrides(
    load_css_data: impl Fn(&str),
    path: &Path,
    fallback: &str,
    overrides: &str,
    inject_base_tokens: bool,
) -> CssFileLoadResult {
    // Compatibility tokens would make an empty base file appear nonempty
    let (contents, result) = match read_runtime_css(path) {
        Ok(contents) if !contents.trim().is_empty() => (contents, CssFileLoadResult::custom()),
        Ok(_) => (fallback.to_owned(), CssFileLoadResult::empty_fallback()),
        Err(err) => {
            let file = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("css");
            warn!(
                ?err,
                file, "failed to read css file; falling back to defaults"
            );
            (
                fallback.to_owned(),
                CssFileLoadResult::read_failure(err.to_string()),
            )
        }
    };
    // Generated token definitions must not change the precedence of user edits
    let is_default = contents.trim() == fallback.trim();
    let contents = if inject_base_tokens {
        ensure_base_tokens(&contents, path)
    } else {
        contents
    };
    let merged = merge_css_with_overrides(contents, is_default, overrides);
    // GTK receives raw bytes, so relative asset paths need an explicit base
    load_css_data(&rebase_relative_css_asset_urls(&merged, path));
    result
}

/// Read one configured stylesheet through the shared no-follow regular-file boundary
fn read_runtime_css(path: &Path) -> io::Result<String> {
    let bytes = read_regular_file_bounded(path, MAX_CSS_FILE_BYTES)?;
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
