use crate::render_default_config_toml;
use crate::Config;

#[test]
fn full_template_explains_panel_geometry() {
    let rendered = render_default_config_toml(&Config::default()).expect("render defaults");
    assert!(rendered.contains("# Vertical size as a percent of usable monitor height"));
    assert!(rendered.contains("height = 84"));
    assert!(rendered.contains("# height_override = 1487"));
    assert!(!rendered
        .lines()
        .any(|line| line.trim() == "height_override = 1487"));
    assert!(rendered.contains("# Exact pixel height override"));
    assert!(rendered.contains("# Disable panel animation and moving text"));
    assert!(rendered.contains("reduced_motion = false"));
    assert!(rendered.contains("pause_on_hover = true"));
}

#[test]
fn full_template_preserves_multiline_values() {
    let mut config = Config::default();
    config.general.log_level = Some("info\nheight = 84\nreduced_motion = false\n".into());
    let rendered = render_default_config_toml(&config).expect("render");
    let decoded: Config = toml::from_str(&rendered).expect("valid template");
    assert_eq!(decoded.general.log_level, config.general.log_level);
}

#[test]
fn full_template_accepts_an_appended_rule() {
    let mut text = render_default_config_toml(&Config::default()).expect("render");
    text.push_str("\n[[rules]]\nclaimed_app = 'Example'\nsilent = true\n");
    let parsed = Config::parse(&text).expect("append rule");
    assert_eq!(parsed.rules[0].silent, Some(true));
}

#[test]
fn editing_guides_include_the_available_layout_choices() {
    let starter = crate::render_starter_config_toml().expect("starter");
    let full = render_default_config_toml(&Config::default()).expect("full example");
    assert!(full.contains("Search and quick settings reveal"));
    for text in [starter, full] {
        assert!(text.contains("[widgets]"));
        assert!(text.contains("density = \"compact\""));
        assert!(text.contains("section_spacing"));
        assert!(text.contains("slider_spacing"));
        assert!(text.contains("text_spacing"));
        assert!(text.contains("image_spacing"));
        assert!(text.contains("thumbnail_size"));
        assert!(text.contains("flat"));
        assert!(text.contains("slide_up"));
        assert!(text.contains("grouping = \"collapsed\""));
    }
}

#[test]
fn commented_popup_example_is_ready_to_enable() {
    for template in [
        crate::render_starter_config_toml().expect("starter"),
        render_default_config_toml(&Config::default()).expect("full"),
    ] {
        let example = template
            .lines()
            .skip_while(|line| *line != "# [popups.layout]")
            .take_while(|line| line.starts_with("# "))
            .map(|line| line.trim_start_matches("# "))
            .collect::<Vec<_>>()
            .join("\n");
        let config = Config::parse(&example).expect("parse popup example");
        assert!(config.popups.layout.is_some());
        assert_eq!(config.rules[0].popup_timeout_ms, Some(2200));
    }
}
