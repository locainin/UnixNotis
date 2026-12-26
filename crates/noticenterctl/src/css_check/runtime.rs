use unixnotis_core::{Config, PANEL_RUNTIME_WIDTH_MIN};

pub(super) fn panel_width_floor_warning(config: &Config) -> Option<String> {
    if config.panel.width >= PANEL_RUNTIME_WIDTH_MIN {
        return None;
    }

    // Small panel widths can look ignored because the center clamps them later
    Some(format!(
        "[panel].width={} is below the runtime floor of {}; unixnotis-center will clamp it and the panel may look wider than config or css edits suggest",
        config.panel.width, PANEL_RUNTIME_WIDTH_MIN
    ))
}
