//! Runtime adjustments for slider widget backends

use super::super::{NumericParseMode, SliderWidgetConfig};
use crate::program_in_path;
use tracing::warn;

pub(in super::super) fn apply_volume_backend(volume: &mut SliderWidgetConfig) {
    if !volume.enabled {
        return;
    }
    let is_wpctl_default = volume.get_cmd == SliderWidgetConfig::wpctl_get()
        && volume.set_cmd == SliderWidgetConfig::wpctl_set()
        && volume
            .toggle_cmd
            .as_ref()
            .is_some_and(|cmd| *cmd == SliderWidgetConfig::wpctl_toggle());
    // Explicit commands and watchers always belong to the configuration
    if !is_wpctl_default {
        return;
    }
    let pactl_available = program_in_path("pactl");
    if volume.watch_cmd.is_none() && pactl_available {
        volume.watch_cmd = Some(SliderWidgetConfig::pactl_watch());
    }
    if program_in_path("wpctl") {
        return;
    }
    if pactl_available {
        // pactl is the compatible fallback when wpctl is not installed
        volume.get_cmd = SliderWidgetConfig::pactl_get();
        volume.set_cmd = SliderWidgetConfig::pactl_set();
        volume.toggle_cmd = Some(SliderWidgetConfig::pactl_toggle());
        // Fall back to auto parsing because pactl output differs from wpctl ratios
        volume.parse_mode = NumericParseMode::Auto;
    } else {
        // Disable the widget explicitly when no supported backend is present
        warn!("volume widget disabled: missing wpctl and pactl backends");
        volume.enabled = false;
    }
}

#[cfg(test)]
#[path = "tests/widgets.rs"]
mod tests;
