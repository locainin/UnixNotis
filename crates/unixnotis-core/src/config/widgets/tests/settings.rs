use crate::{ToggleLayout, WidgetDensity, WidgetsConfig};

#[test]
fn default_widgets_keep_expected_grid_shape() {
    let widgets = WidgetsConfig::default();

    // These counts define the visible stock control-center sections
    assert_eq!(widgets.toggle_layout, ToggleLayout::Horizontal);
    assert_eq!(widgets.density, WidgetDensity::Compact);
    assert_eq!(widgets.toggle_columns, 2);
    assert_eq!(widgets.stat_columns, 3);
    assert_eq!(widgets.card_columns, 1);
    assert_eq!(widgets.toggles.len(), 4);
    assert_eq!(widgets.stats.len(), 3);
    assert_eq!(widgets.cards.len(), 2);
}

#[test]
fn partial_widgets_toml_keeps_explicit_values_and_current_missing_fields() {
    let widgets: WidgetsConfig = toml::from_str(
        r#"
        toggle_layout = "vertical"
        density = "comfortable"
        toggle_columns = 3
        refresh_interval_ms = 2500
        "#,
    )
    .expect("partial widgets config should parse");

    assert_eq!(widgets.toggle_layout, ToggleLayout::Vertical);
    assert_eq!(widgets.density, WidgetDensity::Comfortable);
    assert_eq!(widgets.toggle_columns, 3);
    assert_eq!(widgets.refresh_interval_ms, 2500);
    assert_eq!(widgets.stat_columns, 3);
    assert_eq!(widgets.card_columns, 1);
    assert_eq!(widgets.cards.len(), WidgetsConfig::default().cards.len());
    assert!(widgets.cards.iter().all(|card| !card.enabled));
    assert_eq!(widgets.volume.label, "Volume");
}

#[test]
fn partial_widgets_use_the_current_grid_shape() {
    let widgets: WidgetsConfig =
        toml::from_str("refresh_interval_ms = 2500").expect("partial widgets should parse");

    assert_eq!(widgets.density, WidgetDensity::Compact);
    assert_eq!(widgets.toggle_columns, 2);
    assert_eq!(widgets.stat_columns, 3);
    assert_eq!(widgets.card_columns, 1);
}

#[test]
fn empty_widget_arrays_replace_stock_sections() {
    let widgets: WidgetsConfig = toml::from_str(
        r"
        toggles = []
        stats = []
        cards = []
        ",
    )
    .expect("empty widget arrays should parse");

    assert!(widgets.toggles.is_empty());
    assert!(widgets.stats.is_empty());
    assert!(widgets.cards.is_empty());
    assert!(widgets.volume.enabled);
    assert!(widgets.brightness.enabled);
}

#[test]
fn mixed_widget_rows_survive_round_trip() {
    let report = crate::Config::parse_with_report(
        r#"
        [widgets]
        rows = [
            ["media"],
            [{ group = "mix", span = 2, rows = [["volume"], ["brightness"]] }, "stat.ram"],
            ["toggle.1", { widget = "stat.cpu", span = 3 }],
        ]
        [widgets.volume]
        get_cmd = { mode = "direct", program = "read-volume" }
    "#,
    )
    .expect("mixed rows");
    assert!(report.diagnostics.iter().all(|d| d
        .path
        .as_deref()
        .is_none_or(|path| !path.starts_with("widgets.rows"))));
    let text = toml::to_string(&report.config).expect("preset config");
    assert!(text.contains("stat.ram"));
    assert_eq!(
        crate::Config::parse(&text)
            .expect("round-trip widget rows")
            .widgets
            .rows,
        report.config.widgets.rows
    );
}

#[test]
fn invalid_widget_rows_explain_the_problem() {
    for (rows, reason) in [
        ("[[]]", "empty"),
        ("[['bogus']]", "bogus"),
        ("[['stat.memory']]", "stat.ram"),
        ("[['stat.0']]", "stat.0"),
        ("[['stat.cpu'], ['stat.1']]", "stat.1"),
        ("[['stats', 'stat.cpu']]", "stat.cpu"),
        ("[['brightness'], [{group='m',rows=[['sliders']]}]]", "sliders"),
        ("[[{group='a b',rows=[['media']]}]]", "group"),
        ("[[{group='row',rows=[['media']]}]]", "reserved"),
        ("[[{group='group',rows=[['media']]}]]", "reserved"),
        ("[[{group='m',rows=[]}]]", "empty"),
        ("[[{widget='volume',span=0}]]", "span"),
        ("[[{widget='volume',span=12}, 'brightness']]", "12"),
        ("[[{group='a', rows=[[{group='b',rows=[[{group='c',rows=[[{group='d',rows=[['media']]}]]}]]}]]}]]", "deep"),
    ] {
        let err = crate::Config::parse(&format!("[widgets]\nrows={rows}")).expect_err(rows);
        assert!(err.to_string().contains(reason), "{rows} produced {err}");
    }
}

#[test]
fn rows_resolve_kinds_only_among_enabled_widgets() {
    let text = "[widgets]\nstats = [{kind='cpu'}, {kind='cpu',enabled=true}, {kind='cpu',enabled=true}]\nrows=";
    for (name, reason) in [
        ("stat.cpu", "stat.2 or stat.3"),
        ("stat.1", "disabled"),
        ("stat.4", "only 3"),
        ("stat.memory", "stat.2"),
    ] {
        let err = crate::Config::parse(&format!("{text}[['{name}']]")).expect_err(name);
        assert!(err.to_string().contains(reason), "{name} produced {err}");
    }
    assert!(crate::Config::parse(&format!("{text}[['stat.2','stat.3']]")).is_ok());
}

#[test]
fn widget_ids_are_validated_across_sections() {
    for (input, reason) in [
        ("[widgets.volume]\nid = ''", "widgets.volume.id"),
        (
            "[widgets.brightness]\nid = 'bad id'",
            "widgets.brightness.id",
        ),
        (
            "[[widgets.toggles]]\nid = '.toggle'",
            "widgets.toggles[0].id",
        ),
        ("[[widgets.stats]]\nid = 'cpu/1'", "widgets.stats[0].id"),
        ("[[widgets.cards]]\nid = 'bad\\id'", "widgets.cards[0].id"),
        (
            "[widgets.volume]\nid = 'shared'\n[[widgets.cards]]\nid = 'shared'",
            "duplicate",
        ),
        (
            "[[widgets.stats]]\nid = 'primary'\n[[widgets.stats]]\nid = 'primary'",
            "duplicate",
        ),
    ] {
        let error =
            crate::Config::parse(input).expect_err("invalid widget id must reject the config");
        assert!(error.to_string().contains(reason), "{input}: {error}");
    }
}

#[test]
fn widget_ids_round_trip_independently_of_kind() {
    let id = "Z".repeat(64);
    let config = crate::Config::parse(&format!(
        "\
[[widgets.cards]]
kind = 'weather'
id = '{id}'
[[widgets.cards]]
kind = 'weather'
id = 'Next-day_2'"
    ))
    .expect("same kind can have distinct IDs");
    let saved = toml::to_string(&config).expect("serialize widgets");
    assert!(saved.contains(&id));
    assert!(saved.contains("Next-day_2"));
    assert!(crate::Config::parse(&format!("[[widgets.cards]]\nid = '{id}x'")).is_err());
}
