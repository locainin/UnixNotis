//! Active theme target discovery and path sanity checks for css-check

mod collect;

pub(super) use collect::{check_assets, collect_css_check_inputs_from};

#[cfg(test)]
mod tests;

use super::files::Stylesheet;
use super::report::{CssCheckActiveFile, CssCheckDiagnostic};
use std::path::PathBuf;
use unixnotis_core::ThemePaths;

pub(super) struct CssCheckInputs {
    // These are the real files that move into parse and lint later
    pub(super) files: Vec<Stylesheet>,
    // Active files are shown even when some files collapse onto one parse target
    pub(super) active_files: Vec<CssCheckActiveFile>,
    pub(super) notes: Vec<String>,
    pub(super) diagnostics: Vec<CssCheckDiagnostic>,
}

struct ThemeTarget {
    slot_name: &'static str,
    config_key: &'static str,
    path: PathBuf,
}

fn theme_targets(theme_paths: ThemePaths) -> [ThemeTarget; 5] {
    // Slot order stays fixed so reports remain stable between runs
    [
        ThemeTarget {
            slot_name: "base css",
            config_key: "[theme].base_css",
            path: theme_paths.base_css,
        },
        ThemeTarget {
            slot_name: "panel css",
            config_key: "[theme].panel_css",
            path: theme_paths.panel_css,
        },
        ThemeTarget {
            slot_name: "popup css",
            config_key: "[theme].popup_css",
            path: theme_paths.popup_css,
        },
        ThemeTarget {
            slot_name: "widgets css",
            config_key: "[theme].widgets_css",
            path: theme_paths.widgets_css,
        },
        ThemeTarget {
            slot_name: "media css",
            config_key: "[theme].media_css",
            path: theme_paths.media_css,
        },
    ]
}
