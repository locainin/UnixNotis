use super::*;
use crate::test_support::TempDirGuard;

#[test]
fn stock_stylesheets_pass_static_checks() {
    use unixnotis_core::{
        DEFAULT_BASE_CSS, DEFAULT_MEDIA_CSS, DEFAULT_PANEL_CSS, DEFAULT_POPUP_CSS,
        DEFAULT_WIDGETS_CSS,
    };
    let root = TempDirGuard::new("stock-default");
    root.write("base.css", DEFAULT_BASE_CSS);
    root.write("panel.css", DEFAULT_PANEL_CSS);
    root.write("popup.css", DEFAULT_POPUP_CSS);
    root.write("widgets.css", DEFAULT_WIDGETS_CSS);
    root.write("media.css", DEFAULT_MEDIA_CSS);
    let report = build_report_with_parser(
        &root.path().join("config.toml"),
        &Config::default(),
        |_, _, _| Ok(Vec::new()),
    )
    .expect("report");
    assert_eq!(report.checked_files, 5);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

#[test]
fn report_builder_rejects_a_missing_config_directory() {
    let config_path = std::env::temp_dir()
        .join(format!(
            "unixnotis-css-report-missing-{}",
            std::process::id()
        ))
        .join("config.toml");

    let error = build_report(&config_path, &Config::default())
        .expect_err("a missing config directory must be rejected");

    assert!(error.to_string().contains("config directory not found"));
}

#[test]
fn missing_active_css_file_remains_an_error_inside_the_completed_report() {
    let fixture = TempDirGuard::new("missing-layer");
    let root = fixture.path();
    let config_path = root.join("config.toml");
    let config = Config::default();
    std::fs::write(&config_path, "").expect("write CSS report config");
    let paths = config.resolve_theme_paths_from(root);
    for path in [
        paths.base_css,
        paths.popup_css,
        paths.widgets_css,
        paths.media_css,
    ] {
        std::fs::write(path, "/* readable CSS layer */").expect("write readable CSS layer");
    }

    let report = build_report_with_parser(&config_path, &config, |_files, _root, _display| {
        Ok(Vec::new())
    })
    .expect("per-file failures belong in the completed report");

    assert_eq!(report.error_count(), 1);
    assert_eq!(report.diagnostics.len(), 1, "one problem per missing layer");
    assert!(report.diagnostics.iter().any(|diagnostic| diagnostic
        .message
        .contains("configured panel css target is missing")));
}

#[test]
fn lint_and_geometry_use_the_collected_stylesheet() {
    let root = TempDirGuard::new("capture");
    let path = root.write("base.css", ".a { color: red; color: blue; }");
    let result = build_report_with_parser(
        &root.path().join("config.toml"),
        &Config::default(),
        |_, _, _| {
            // A save between GTK validation and static analysis must not trigger a fresh read
            std::fs::remove_file(&path).expect("remove original");
            Ok(Vec::new())
        },
    );
    let report = result.expect("the text analysis uses the captured contents");
    assert_eq!(report.error_count(), 4);
    assert_eq!(
        report
            .diagnostics
            .iter()
            .filter(|d| d.message.contains("duplicate property"))
            .count(),
        1
    );
}

#[test]
fn malformed_layer_cannot_hide_variables_in_other_files() {
    let root = TempDirGuard::new("layers");
    root.write("base.css", "/* unfinished");
    root.write(
        "panel.css",
        ":root { --gap: 8px; } .unixnotis-panel { padding: var(--gap); }",
    );
    let report = build_report_with_parser(
        &root.path().join("config.toml"),
        &Config::default(),
        |_, _, _| Ok(Vec::new()),
    )
    .expect("report");
    assert!(
        !report
            .diagnostics
            .iter()
            .any(|d| d.message.contains("uses var()")),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn geometry_follows_provider_priority_even_for_shared_files() {
    for (base, expected_files) in [("z.css", 5), ("a.css", 4)] {
        let root = TempDirGuard::new("theme-priority");
        let mut config = Config::default();
        config.theme.base_css = base.into();
        config.theme.widgets_css = "a.css".into();
        // Widgets override the panel even when the same file also runs as the base provider
        if base != config.theme.widgets_css {
            root.write(base, "");
        }
        root.write("panel.css", ".unixnotis-toggle { min-width: 8px; }");
        root.write("a.css", ".unixnotis-toggle { min-width: 900px; }");
        root.write("popup.css", "");
        root.write("media.css", "");

        let report =
            build_report_with_parser(&root.path().join("config.toml"), &config, |_, _, _| {
                Ok(Vec::new())
            })
            .expect("report");

        assert_eq!(report.error_count(), 0);
        assert_eq!(report.checked_files, expected_files);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.message.contains("toggle grid")),
            "base = {base}"
        );
    }
}
