//! CSS url(...) asset rebasing helpers

use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

use gtk::gio;
use gtk::prelude::FileExt;
use unixnotis_core::{
    collect_css_import_value_spans, collect_css_url_spans, has_valid_percent_encoding,
};
use url::Url;

pub(super) fn rebase_relative_css_asset_urls<'a>(
    contents: &'a str,
    css_path: &Path,
) -> Cow<'a, str> {
    // Preserve invalid input for the provider's normal diagnostics
    let Ok(mut spans) = collect_css_url_spans(contents) else {
        return Cow::Borrowed(contents);
    };
    if contents.contains('@') {
        let Ok(imports) = collect_css_import_value_spans(contents) else {
            return Cow::Borrowed(contents);
        };
        // Merge the two ordered scanners only when quoted imports are present
        if !imports.is_empty() {
            spans.extend(imports);
            spans.sort_unstable_by_key(|span| span.value_start);
            // A malformed url() can contain an apparent import. Leave both for GTK to diagnose
            if spans
                .windows(2)
                .any(|pair| pair[0].value_end > pair[1].value_start)
            {
                return Cow::Borrowed(contents);
            }
        }
    }
    let mut rewritten = String::new();
    let mut last_index = 0;
    for span in spans {
        if span.ambiguous {
            continue;
        }
        let Some(uri) = rebase_relative_asset_ref_to_file_uri(&span.value, css_path) else {
            continue;
        };
        // Copy only when a relative reference actually needs rewriting
        if last_index == 0 {
            rewritten.reserve(contents.len());
        }
        rewritten.push_str(&contents[last_index..span.value_start]);
        rewritten.push_str(&uri);
        last_index = span.value_end;
    }

    if last_index == 0 {
        return Cow::Borrowed(contents);
    }
    rewritten.push_str(&contents[last_index..]);
    Cow::Owned(rewritten)
}

fn rebase_relative_asset_ref_to_file_uri(asset_ref: &str, css_path: &Path) -> Option<String> {
    let trimmed = asset_ref.trim();
    if trimmed.is_empty() {
        return None;
    }

    if Url::parse(trimmed).is_ok() {
        // Absolute URIs already carry their own scheme and must not become local filesystem paths
        return None;
    }

    let relative = Path::new(trimmed);
    if relative.is_absolute() {
        // Absolute filesystem paths are already explicit and do not need CSS rebasing here
        return None;
    }

    // Relative CSS asset refs are anchored to the stylesheet directory, not the process cwd
    // A bare filename has an empty parent, so resolve the full stylesheet first
    let absolute = std::path::absolute(css_path).ok()?;
    let base_dir = absolute.parent()?;
    if has_valid_percent_encoding(trimmed.as_bytes()) {
        let normalized_base = normalize_lexical_path(base_dir);
        let base_url = Url::from_directory_path(normalized_base).ok()?;
        let resolved_url = base_url.join(trimmed).ok()?;
        if resolved_url.scheme() == "file"
            && resolved_url.host_str().is_none()
            && resolved_url.query().is_none()
            && resolved_url.fragment().is_none()
        {
            // URL joining decodes the portable reference only when GTK opens the final file URI
            return Some(resolved_url.into());
        }
    }
    // GTK understands file:// URIs even when the provider is loaded from raw merged CSS bytes
    let resolved = normalize_lexical_path(&base_dir.join(relative));
    Some(gio::File::for_path(resolved).uri().to_string())
}

pub(in crate::css) fn local_reference_path(target: &str, sheet: &Path) -> Option<PathBuf> {
    let target = target.trim();
    if target.starts_with("//") {
        return None;
    }
    if Path::new(target).is_absolute() {
        return Some(normalize_lexical_path(Path::new(target)));
    }
    // Use exactly the URI supplied to GTK, including encoded spaces and parent segments
    let uri = rebase_relative_asset_ref_to_file_uri(target, sheet);
    let url = Url::parse(uri.as_deref().unwrap_or(target)).ok()?;
    if url.scheme() != "file"
        || url.host_str().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    url.to_file_path().ok()
}

fn normalize_lexical_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(Path::new("/")),
            Component::CurDir => {}
            Component::Normal(part) => normalized.push(part),
            Component::ParentDir => match normalized.components().next_back() {
                Some(Component::Normal(_)) => {
                    // One parent segment cancels one earlier normal segment when that is possible
                    normalized.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                // Leading `..` must be preserved when there is nothing earlier to fold away
                _ => normalized.push(".."),
            },
        }
    }
    normalized
}

#[cfg(test)]
#[path = "tests/paths.rs"]
mod path_tests;
#[cfg(test)]
#[path = "tests/rebase.rs"]
mod rebase_tests;
