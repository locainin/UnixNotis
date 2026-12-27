use super::super::render_default_config_toml;
use crate::Config;

#[test]
fn reset_uses_the_same_annotated_default_renderer() {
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
    assert!(rendered.contains("# Disable panel animation"));
    assert!(rendered.contains("pause_on_hover = true"));
}
