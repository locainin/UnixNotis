use super::super::files::{format_display_path, Stylesheet};
use super::super::report::{CssCheckCategory, CssCheckDiagnostic};
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

use super::dependencies::collect_import_dependency_states;
use super::model::{CachedParseDiagnostic, CssFileIdentity, CssParseWorkItem};
use super::parse::{parse_css_file_with_gtk, render_cached_diagnostics};
use super::store::{default_css_parse_cache_path, CssParseCacheState};

pub(in super::super) fn validate_css_parse_files(
    files: &mut [Stylesheet],
    config_dir: &Path,
    display_root: &str,
) -> Result<Vec<CssCheckDiagnostic>> {
    let cache_path = default_css_parse_cache_path();
    run_cached_parse_session(
        files,
        config_dir,
        display_root,
        cache_path.as_deref(),
        parse_css_file_with_gtk,
    )
}

pub(in super::super) fn run_cached_parse_session<F>(
    files: &mut [Stylesheet],
    config_dir: &Path,
    display_root: &str,
    cache_path: Option<&Path>,
    mut parse_file: F,
) -> Result<Vec<CssCheckDiagnostic>>
where
    F: FnMut(&CssParseWorkItem) -> Result<Vec<CachedParseDiagnostic>>,
{
    // Cache state is optional so tests can inject a fixed path or skip persistence
    let mut cache = cache_path.map(|path| CssParseCacheState::load(path.to_path_buf()));
    let mut diagnostics = Vec::new();

    'layers: for sheet in files {
        // Capture errors belong to this layer even when a dependency disappears during validation
        let display_path = format_display_path(config_dir, display_root, &sheet.path);
        let mut capture = |result: Result<CssParseWorkItem>| match result {
            Ok(item) => Some(item),
            Err(error) => {
                diagnostics.push(CssCheckDiagnostic::error(
                    CssCheckCategory::Parse,
                    display_path.clone(),
                    None,
                    None,
                    format!("{error:#}"),
                    None,
                ));
                None
            }
        };
        let Some(mut current) = capture(build_parse_work_item(sheet)) else {
            continue;
        };
        // Cached hits still get rendered into fresh user-facing diagnostics
        if let Some(cached_diagnostics) = cache
            .as_mut()
            .map(|cache| cache.lookup(&current))
            .transpose()?
            .flatten()
        {
            // A cache hit is usable only while the live path still matches its captured key
            let Some(refreshed) = capture(refresh_parse_work_item(sheet)) else {
                continue;
            };
            if refreshed == current {
                let cached_diagnostics = render_cached_diagnostics(
                    cached_diagnostics,
                    &current,
                    config_dir,
                    display_root,
                );
                diagnostics.extend(cached_diagnostics);
                continue;
            }
            current = refreshed;
        }

        for attempt in 0..2 {
            // The helper may read a live path, so its result needs a matching post-parse snapshot
            let fresh_diagnostics = parse_file(&current)?;
            let Some(after_parse) = capture(refresh_parse_work_item(sheet)) else {
                continue 'layers;
            };
            if after_parse == current {
                diagnostics.extend(render_cached_diagnostics(
                    &fresh_diagnostics,
                    &current,
                    config_dir,
                    display_root,
                ));
                if let Some(cache) = cache.as_mut() {
                    cache.store(&current, fresh_diagnostics)?;
                }
                continue 'layers;
            }

            if attempt == 0 {
                // One retry handles ordinary editor replace-and-rename saves without polling
                current = after_parse;
            }
        }

        diagnostics.push(CssCheckDiagnostic::warning(
            CssCheckCategory::Parse,
            display_path,
            "stylesheet changed repeatedly during validation; run css-check again after edits settle",
        ));
    }

    if let Some(cache) = cache {
        cache.save();
    }

    Ok(diagnostics)
}

fn refresh_parse_work_item(sheet: &mut Stylesheet) -> Result<CssParseWorkItem> {
    *sheet = Stylesheet::read(&sheet.path)?;
    build_parse_work_item(sheet)
}

fn build_parse_work_item(sheet: &Stylesheet) -> Result<CssParseWorkItem> {
    let canonical_path = fs::canonicalize(&sheet.path)
        .with_context(|| format!("resolve css file {}", sheet.path.display()))?;
    Ok(CssParseWorkItem {
        load_path: sheet.path.clone(),
        dependencies: collect_import_dependency_states(sheet, &canonical_path)?,
        canonical_path,
        identity: CssFileIdentity::from_metadata(&sheet.metadata)?,
        content_hash: blake3::hash(sheet.text.as_bytes()).to_hex().to_string(),
    })
}
