use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use super::*;
use crate::CommandSpec;
use crate::{Config, ConfigDiagnosticKind};

struct CapturedWriter(Arc<Mutex<Vec<u8>>>);

impl Write for CapturedWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .map_err(|_poisoned| io::Error::other("captured log lock poisoned"))?
            .write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn current_empty_exact_media_policy_emits_a_warning() {
    let input = "[media]\nlocal_art_policy = \"exact_executable_only\"\n";
    let report = Config::parse_with_report(input).expect("current config should parse");
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "config.media.empty-exact-allowlist"
            && diagnostic.kind == ConfigDiagnosticKind::Warning
    }));
}

#[test]
fn adjustment_diagnostics_report_safe_scalar_changes_and_hide_commands() {
    let mut before = Config::default();
    before.widgets.refresh_interval_ms = 1;
    before.widgets.volume.get_cmd =
        CommandSpec::direct("private-volume-command-sentinel", [] as [&str; 0]);
    let mut after = before.clone();
    after.widgets.refresh_interval_ms = 100;
    after.widgets.volume.get_cmd = CommandSpec::direct("pactl", ["get-sink-volume"]);

    let snapshot = Value::try_from(before).expect("serialize initial config");
    let diagnostics = adjustment_diagnostics(&snapshot, &after);

    assert!(diagnostics.iter().any(|item| {
        item.path.as_deref() == Some("widgets.refresh_interval_ms")
            && item.original.as_deref() == Some("1")
            && item.effective.as_deref() == Some("100")
    }));
    assert!(diagnostics.iter().any(|item| {
        item.path
            .as_deref()
            .is_some_and(|path| path.starts_with("widgets.volume.get_cmd"))
            && item.code == "config.widgets.volume-backend-selected"
    }));
    let rendered = format!("{diagnostics:?}");
    assert!(!rendered.contains("private-volume-command-sentinel"));
    assert!(!rendered.contains("pactl"));
}

#[test]
fn typo_hints_only_offer_unique_sibling_fields() {
    let fields = toml::toml! {
        [panel]
        width = 420
        title = "custom"
        [other]
        title = "text"
        tiles = 4
    };
    let schema = Value::Table(fields);
    assert_eq!(
        nearby_field("panel.wdith", &schema).as_deref(),
        Some("panel.width")
    );
    assert_eq!(nearby_field("other.tile", &schema), None);
    assert_eq!(nearby_field("other.wdith", &schema), None);
    assert_eq!(nearby_field("panel.custm", &schema), None);
}

#[test]
fn unknown_key_diagnostic_uses_stable_code_and_warning_kind() {
    let diagnostic = unknown_key_diagnostic("panel.search_visble".to_string(), None);

    assert_eq!(diagnostic.code, "config.unknown-key");
    assert_eq!(diagnostic.kind, ConfigDiagnosticKind::Warning);
    assert_eq!(diagnostic.path.as_deref(), Some("panel.search_visble"));
}

#[test]
fn array_adjustments_report_length_and_changed_items_exactly_once() {
    let before = Value::Array(vec![Value::Integer(1)]);
    let after = Value::Array(vec![Value::Integer(2), Value::Integer(3)]);
    let mut diagnostics = Vec::new();

    collect_adjustments("items", &before, &after, &mut diagnostics);

    assert_eq!(diagnostics.len(), 2);
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.path.as_deref() == Some("items")
            && diagnostic.original.as_deref() == Some("1 item(s)")
            && diagnostic.effective.as_deref() == Some("2 item(s)")
    }));
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.path.as_deref() == Some("items[0]")));
}

#[test]
fn adjustment_codes_cover_each_runtime_correction_family() {
    for path in [
        "widgets.volume.enabled",
        "widgets.volume.get_cmd",
        "widgets.volume.set_cmd",
        "widgets.volume.toggle_cmd",
        "widgets.volume.watch_cmd",
        "widgets.volume.parse_mode",
    ] {
        assert_eq!(
            adjustment_code(path),
            "config.widgets.volume-backend-selected"
        );
    }

    for path in [
        "widgets.refresh_interval_ms",
        "widgets.refresh_interval_slow_ms",
    ] {
        assert_eq!(adjustment_code(path), "config.widgets.refresh-clamped");
    }
    for path in ["history.max_entries", "history.max_active"] {
        assert_eq!(adjustment_code(path), "config.history.limit-clamped");
    }
    for path in [
        "widgets.toggles[0].plugin",
        "widgets.stats[0].plugin",
        "widgets.cards[0].plugin",
    ] {
        assert_eq!(adjustment_code(path), "config.widget.plugin-disabled");
    }
    for path in [
        "widgets.toggles[0].label",
        "widgets.stats[0].label",
        "widgets.cards[0].label",
    ] {
        assert_eq!(adjustment_code(path), "config.widgets.value-adjusted");
    }
    for path in ["widgets.volume.min", "widgets.brightness.min"] {
        assert_eq!(adjustment_code(path), "config.widgets.slider-adjusted");
    }
    for (path, code) in [
        ("panel.width", "config.panel.value-adjusted"),
        ("popups.width", "config.popups.value-adjusted"),
        ("media.art_size_px", "config.media.value-adjusted"),
        ("theme.border_width", "config.theme.value-adjusted"),
        ("general.dnd_default", "config.value-adjusted"),
    ] {
        assert_eq!(adjustment_code(path), code);
    }
}

#[test]
fn adjustment_messages_are_specific_and_never_empty() {
    for (path, expected) in [
        (
            "widgets.volume.watch_cmd",
            "Volume watcher selected from available audio tools",
        ),
        (
            "widgets.stats[0].plugin",
            "Invalid widget plugin configuration was disabled",
        ),
        (
            "widgets.refresh_interval_ms",
            "Refresh interval was adjusted to a safe runtime value",
        ),
        (
            "history.max_entries",
            "History limit was adjusted to a safe runtime value",
        ),
        (
            "widgets.toggle_columns",
            "Widget configuration was adjusted before use",
        ),
        ("panel.width", "Panel configuration was adjusted before use"),
        (
            "popups.width",
            "Popup configuration was adjusted before use",
        ),
        (
            "media.art_size_px",
            "Media configuration was adjusted before use",
        ),
        (
            "theme.border_width",
            "Theme configuration was adjusted before use",
        ),
        (
            "general.dnd_default",
            "Configuration value was adjusted before use",
        ),
    ] {
        assert_eq!(adjustment_message(path), expected);
    }
}

#[test]
fn safe_values_distinguish_finite_and_non_finite_numbers() {
    assert_eq!(safe_value(&Value::Float(1.25)), "1.25");
    assert_eq!(safe_value(&Value::Float(f64::NAN)), "non-finite number");
    assert_eq!(
        safe_value(&Value::Float(f64::INFINITY)),
        "non-finite number"
    );
}

fn capture_logs(action: impl FnOnce()) -> String {
    let output = Arc::new(Mutex::new(Vec::new()));
    let writer_output = output.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(move || CapturedWriter(writer_output.clone()))
        .finish();
    tracing::subscriber::with_default(subscriber, action);
    let bytes = output
        .lock()
        .expect("lock captured diagnostic output")
        .clone();
    String::from_utf8(bytes).expect("diagnostic output should be UTF-8")
}

#[test]
fn diagnostic_logger_emits_each_current_diagnostic() {
    let diagnostics = vec![
        unknown_key_diagnostic("panel.unknown".to_string(), None),
        unknown_key_diagnostic("media.unknown".to_string(), None),
    ];

    let rendered = capture_logs(|| log_config_diagnostics(&diagnostics));
    assert!(rendered.contains("config.unknown-key"));
    assert!(rendered.contains("panel.unknown"));
    assert!(rendered.contains("media.unknown"));
}

#[test]
fn card_limit_warns_once_with_the_final_count() {
    let mut config = Config::default();
    let widgets = &mut config.widgets;
    widgets
        .toggles
        .resize_with(crate::MAX_TOGGLE_WIDGETS, Default::default);
    widgets
        .stats
        .resize_with(crate::MAX_STAT_WIDGETS, Default::default);
    widgets
        .cards
        .resize_with(crate::MAX_CARD_WIDGETS + 1, Default::default);

    let rendered = capture_logs(|| crate::config::runtime::sanitize_config(&mut config));

    let kept = crate::MAX_TOTAL_WIDGETS - crate::MAX_TOGGLE_WIDGETS - crate::MAX_STAT_WIDGETS;
    assert_eq!(config.widgets.cards.len(), kept);
    assert_eq!(rendered.matches("widget count exceeded").count(), 1);
    assert!(rendered.contains(&format!("kept={kept}")));
}

#[test]
fn reports_added_removed_and_changed_keys_in_path_order() {
    let report = Config::parse_with_report(
        "[media.source_aliases]\nSpotify = 'Player'\nother = ' Other '\nuntouched = 'Label'\n",
    )
    .expect("parse aliases");
    let changes: Vec<_> = report
        .diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let alias = diagnostic
                .path
                .as_deref()?
                .strip_prefix("media.source_aliases.")?;
            Some((
                alias,
                diagnostic.original.is_some(),
                diagnostic.effective.is_some(),
            ))
        })
        .collect();
    assert_eq!(
        changes,
        [
            ("Spotify", true, false),
            ("other", true, true),
            ("spotify", false, true)
        ]
    );
}
