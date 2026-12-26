//! Structured configuration load diagnostics

use serde::Serialize;
use toml::Value;
use tracing::{info, warn};

use super::Config;

/// Classification used by configuration diagnostics and doctor output
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigDiagnosticKind {
    /// Extra context that does not indicate a problem
    Note,
    /// Accepted input that is suspicious or was ignored
    Warning,
    /// A value changed before reaching runtime code
    Adjustment,
}

/// One stable explanation of how configuration input was interpreted
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ConfigDiagnostic {
    /// Stable machine-readable identifier
    pub code: &'static str,
    /// Diagnostic classification
    pub kind: ConfigDiagnosticKind,
    /// Dotted configuration key when one value caused the result
    pub path: Option<String>,
    /// Human-readable summary that is safe to share
    pub message: String,
    /// Original non-sensitive scalar value or structural description
    pub original: Option<String>,
    /// Effective non-sensitive scalar value or structural description
    pub effective: Option<String>,
}

/// Accepted configuration plus every warning and runtime adjustment
#[derive(Clone, Debug)]
pub struct ConfigLoadReport {
    /// Effective configuration used by runtime callers
    pub config: Config,
    /// Stable diagnostics produced while accepting the input
    pub diagnostics: Vec<ConfigDiagnostic>,
}

pub(super) fn empty_exact_media_policy_diagnostic(config: &Config) -> Option<ConfigDiagnostic> {
    let media = &config.media;
    (media.local_art_policy == crate::MediaLocalArtPolicy::ExactExecutableOnly
        && media.local_art_executable_allowlist.is_empty())
    .then(|| ConfigDiagnostic {
        code: "config.media.empty-exact-allowlist",
        kind: ConfigDiagnosticKind::Warning,
        path: Some("media.local_art_policy".to_string()),
        message:
            "Exact local artwork policy has an empty executable allowlist; artwork is disabled"
                .to_string(),
        original: Some("exact_executable_only".to_string()),
        effective: None,
    })
}

pub(super) fn unknown_key_diagnostic(path: String, schema: Option<&Value>) -> ConfigDiagnostic {
    let mut message = "Unknown configuration key was ignored".to_string();
    if let Some(key) = schema.and_then(|tree| nearby_field(&path, tree)) {
        message.push_str(&format!(". Did you mean {key}?"));
    }
    ConfigDiagnostic {
        code: "config.unknown-key",
        kind: ConfigDiagnosticKind::Warning,
        path: Some(path),
        message,
        original: None,
        effective: None,
    }
}

fn nearby_field(path: &str, mut table: &Value) -> Option<String> {
    // Only compare siblings in the typed config and never use a user value as a suggestion
    let mut parts = path.split('.');
    let name = parts.next_back()?;
    if !(3..=64).contains(&name.len()) || !name.is_ascii() {
        return None;
    }
    for part in parts {
        table = match table {
            Value::Array(values) => values.get(part.parse::<usize>().ok()?)?,
            _ => table.get(part)?,
        };
    }
    // One insertion, removal, substitution or adjacent swap. Never guess between ties
    let mut matches = table.as_table()?.keys().filter(|candidate| {
        candidate.len().abs_diff(name.len()) <= 1 && strsim::osa_distance(name, candidate) == 1
    });
    let suggestion = matches.next()?;
    matches
        .next()
        .is_none()
        .then(|| format!("{}{suggestion}", &path[..path.len() - name.len()]))
}

pub(super) fn adjustment_diagnostics(before: &Value, after: &Config) -> Vec<ConfigDiagnostic> {
    let Ok(after) = Value::try_from(after) else {
        return Vec::new();
    };
    let mut diagnostics = Vec::new();
    collect_adjustments("", before, &after, &mut diagnostics);
    // Stable ordering keeps logs, doctor JSON, and regression fixtures deterministic
    diagnostics.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then_with(|| left.code.cmp(right.code))
    });
    diagnostics
}

fn collect_adjustments(
    path: &str,
    before: &Value,
    after: &Value,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) {
    match (before, after) {
        (Value::Table(before), Value::Table(after)) => {
            // The final sort handles ordering, so the walk needs no separate set of keys
            for (key, value) in before {
                match after.get(key) {
                    Some(updated) if value == updated => continue,
                    Some(updated) => {
                        collect_adjustments(&join_path(path, key), value, updated, diagnostics);
                    }
                    None => diagnostics.push(adjustment(
                        &join_path(path, key),
                        Some(safe_value(value)),
                        None,
                    )),
                }
            }
            for (key, value) in after {
                if !before.contains_key(key) {
                    diagnostics.push(adjustment(
                        &join_path(path, key),
                        None,
                        Some(safe_value(value)),
                    ));
                }
            }
        }
        (Value::Array(before), Value::Array(after)) => {
            // Length changes are useful without exposing any array element text
            if before.len() != after.len() {
                diagnostics.push(adjustment(
                    path,
                    Some(format!("{} item(s)", before.len())),
                    Some(format!("{} item(s)", after.len())),
                ));
            }
            // Shared indices still need field-level diagnostics for structured entries
            for (index, (value, updated)) in before.iter().zip(after).enumerate() {
                if value != updated {
                    collect_adjustments(&format!("{path}[{index}]"), value, updated, diagnostics);
                }
            }
        }
        _ => diagnostics.push(adjustment(
            path,
            Some(safe_value(before)),
            Some(safe_value(after)),
        )),
    }
}

fn adjustment(path: &str, original: Option<String>, effective: Option<String>) -> ConfigDiagnostic {
    ConfigDiagnostic {
        code: adjustment_code(path),
        kind: ConfigDiagnosticKind::Adjustment,
        path: (!path.is_empty()).then(|| path.to_string()),
        message: adjustment_message(path).to_string(),
        original,
        effective,
    }
}

fn adjustment_code(path: &str) -> &'static str {
    // Specific codes remain stable even when the user-facing wording improves
    if [
        "widgets.volume.enabled",
        "widgets.volume.get_cmd",
        "widgets.volume.set_cmd",
        "widgets.volume.toggle_cmd",
        "widgets.volume.watch_cmd",
        "widgets.volume.parse_mode",
    ]
    .iter()
    .any(|field| {
        path.strip_prefix(field)
            .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with('.'))
    }) {
        "config.widgets.volume-backend-selected"
    } else if path == "widgets.refresh_interval_ms" || path == "widgets.refresh_interval_slow_ms" {
        "config.widgets.refresh-clamped"
    } else if path == "history.max_entries" || path == "history.max_active" {
        "config.history.limit-clamped"
    } else if path.starts_with("widgets.toggles")
        || path.starts_with("widgets.stats")
        || path.starts_with("widgets.cards")
    {
        if path.ends_with("plugin") {
            "config.widget.plugin-disabled"
        } else {
            "config.widgets.value-adjusted"
        }
    } else if path.starts_with("widgets.volume") || path.starts_with("widgets.brightness") {
        "config.widgets.slider-adjusted"
    } else if path.starts_with("panel") {
        "config.panel.value-adjusted"
    } else if path.starts_with("popups") {
        "config.popups.value-adjusted"
    } else if path.starts_with("media") {
        "config.media.value-adjusted"
    } else if path.starts_with("theme") {
        "config.theme.value-adjusted"
    } else {
        "config.value-adjusted"
    }
}

fn adjustment_message(path: &str) -> &'static str {
    if path == "widgets.volume.watch_cmd" {
        return "Volume watcher selected from available audio tools";
    }
    if path.ends_with("plugin") {
        "Invalid widget plugin configuration was disabled"
    } else if path.contains("refresh_interval") {
        "Refresh interval was adjusted to a safe runtime value"
    } else if path.starts_with("history") {
        "History limit was adjusted to a safe runtime value"
    } else if path.starts_with("widgets") {
        "Widget configuration was adjusted before use"
    } else if path.starts_with("panel") {
        "Panel configuration was adjusted before use"
    } else if path.starts_with("popups") {
        "Popup configuration was adjusted before use"
    } else if path.starts_with("media") {
        "Media configuration was adjusted before use"
    } else if path.starts_with("theme") {
        "Theme configuration was adjusted before use"
    } else {
        "Configuration value was adjusted before use"
    }
}

fn safe_value(value: &Value) -> String {
    // Commands, labels, paths, and other strings are represented only by character count
    match value {
        Value::Integer(value) => value.to_string(),
        Value::Float(value) if value.is_finite() => value.to_string(),
        Value::Float(_) => "non-finite number".to_string(),
        Value::Boolean(value) => value.to_string(),
        Value::Datetime(_) => "datetime".to_string(),
        Value::String(value) => format!("text length {}", value.chars().count()),
        Value::Array(value) => format!("{} item(s)", value.len()),
        Value::Table(value) => format!("{} field(s)", value.len()),
    }
}

fn join_path(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        child.to_string()
    } else {
        format!("{parent}.{child}")
    }
}

/// Log diagnostics after tracing is initialized
pub fn log_config_diagnostics(diagnostics: &[ConfigDiagnostic]) {
    for diagnostic in diagnostics {
        // Keep original and effective values out of shared logs
        let path = diagnostic.path.as_deref().unwrap_or("config");
        match diagnostic.kind {
            ConfigDiagnosticKind::Warning => {
                warn!(code = diagnostic.code, path, "{}", diagnostic.message);
            }
            ConfigDiagnosticKind::Note | ConfigDiagnosticKind::Adjustment => {
                info!(code = diagnostic.code, path, "{}", diagnostic.message);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/diagnostics.rs"]
mod tests;
