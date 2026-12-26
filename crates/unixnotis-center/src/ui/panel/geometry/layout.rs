//! Panel sizing, anchoring, and keyboard-mode helpers
//!
//! These rules are shared by initial build and later config reloads

use gtk::gdk;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, LayerShell};
use unixnotis_core::{
    Anchor, Config, Margins, PanelKeyboardInteractivity, PANEL_RUNTIME_WIDTH_MIN,
};

use super::super::widgets::PanelWidgets;
use super::monitor;

// Keep panel width reasonable on narrow displays to avoid dominating screen real estate
const PANEL_WIDTH_MONITOR_RATIO_CAP: f32 = 0.32;
// Width floor keeps controls readable when monitor geometry is very small
const PANEL_WIDTH_MIN: i32 = PANEL_RUNTIME_WIDTH_MIN;

pub fn requested_panel_width(root: &gtk::Box) -> i32 {
    // Config application owns this request, so child allocations must never become width input
    // Reading an expanded allocation here creates a feedback loop on every media rebuild
    normalize_panel_width_request(root.width_request())
}

fn normalize_panel_width_request(width_request: i32) -> i32 {
    width_request.max(1)
}

pub(in crate::ui::panel) fn resolve_panel_size(
    config: &Config,
    monitor: Option<&gdk::Monitor>,
    reserved: Option<Margins>,
) -> (i32, i32) {
    // Width is constrained by monitor geometry so defaults stay usable on laptops
    let width = resolve_panel_width(config, monitor);
    let height = resolve_panel_height(config, monitor, reserved).unwrap_or(-1);
    (width, height)
}

pub(in crate::ui::panel) fn apply_anchor(
    window: &impl IsA<gtk::Window>,
    anchor: Anchor,
    margin: Margins,
) {
    for edge in [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left] {
        window.set_anchor(edge, false);
    }
    match anchor {
        Anchor::TopRight => {
            window.set_anchor(Edge::Top, true);
            window.set_anchor(Edge::Right, true);
        }
        Anchor::TopLeft => {
            window.set_anchor(Edge::Top, true);
            window.set_anchor(Edge::Left, true);
        }
        Anchor::BottomRight => {
            window.set_anchor(Edge::Bottom, true);
            window.set_anchor(Edge::Right, true);
        }
        Anchor::BottomLeft => {
            window.set_anchor(Edge::Bottom, true);
            window.set_anchor(Edge::Left, true);
        }
        Anchor::Top => {
            window.set_anchor(Edge::Top, true);
            window.set_anchor(Edge::Left, true);
            window.set_anchor(Edge::Right, true);
        }
        Anchor::Bottom => {
            window.set_anchor(Edge::Bottom, true);
            window.set_anchor(Edge::Left, true);
            window.set_anchor(Edge::Right, true);
        }
        Anchor::Left => {
            window.set_anchor(Edge::Left, true);
            window.set_anchor(Edge::Top, true);
            // Avoid bottom anchoring so computed height and overrides are respected
        }
        Anchor::Right => {
            window.set_anchor(Edge::Right, true);
            window.set_anchor(Edge::Top, true);
            // Avoid bottom anchoring so computed height and overrides are respected
        }
    }

    window.set_margin(Edge::Top, margin.top);
    window.set_margin(Edge::Right, margin.right);
    window.set_margin(Edge::Bottom, margin.bottom);
    window.set_margin(Edge::Left, margin.left);
}

pub fn apply_panel_config(panel: &PanelWidgets, config: &Config, reserved: Option<Margins>) {
    let height = configure_window(panel, config, reserved);
    size_content(panel, height, &config.panel);
}

pub(in crate::ui) fn configure_window(
    panel: &PanelWidgets,
    config: &Config,
    reserved: Option<Margins>,
) -> i32 {
    let monitor = monitor::configured_monitor(config.panel.output.as_deref());
    if let Some(monitor) = monitor.as_ref() {
        panel.window.set_monitor(Some(monitor));
    }

    panel
        .window
        .set_keyboard_mode(map_keyboard_mode(config.panel.keyboard_interactivity));
    apply_anchor(&panel.window, config.panel.anchor, config.panel.margin);

    let (width, height) = resolve_panel_size(config, monitor.as_ref(), reserved);
    // Media and wrapping labels need the new width before measuring vertical space
    panel.root.set_size_request(width, -1);
    height
}

fn feed_limits(height: i32, chrome: i32, minimum: u16) -> (i32, i32) {
    let available = height.saturating_sub(chrome).max(1);
    (i32::from(minimum).clamp(1, available), available)
}

pub(in crate::ui) fn refit_content(
    panel: &PanelWidgets,
    config: &Config,
    reserved: Option<Margins>,
) {
    // Changing the space above the feed should leave the live layer anchors alone
    let monitor = monitor::configured_monitor(config.panel.output.as_deref());
    if let Some(height) = resolve_panel_height(config, monitor.as_ref(), reserved) {
        size_content(panel, height, &config.panel);
    }
}

pub(in crate::ui) fn size_content(
    panel: &PanelWidgets,
    height: i32,
    config: &unixnotis_core::PanelConfig,
) {
    let width = requested_panel_width(&panel.root);
    let scroller = &panel.sections.scroller;
    let fit = config.fit_content && height > 0;
    let policy = if fit {
        gtk::PolicyType::Automatic
    } else {
        gtk::PolicyType::Always
    };
    scroller.set_policy(gtk::PolicyType::Never, policy);
    scroller.set_propagate_natural_height(fit);
    scroller.set_min_content_height(-1);
    scroller.set_max_content_height(-1);
    if fit {
        // Subtract the scroller's own minimum so only surrounding chrome is reserved
        let axis = gtk::Orientation::Vertical;
        // CSS padding and borders can raise the shell minimum above the requested width
        let outer = width.max(panel.root.measure(gtk::Orientation::Horizontal, -1).0);
        let chrome = panel.root.measure(axis, outer).0 - scroller.measure(axis, outer).0;
        let (min, max) = feed_limits(height, chrome, config.feed_min_height);
        scroller.set_max_content_height(max);
        scroller.set_min_content_height(min);
    }
    let request = if fit || height <= 0 { -1 } else { height };
    panel.window.set_default_size(width, request);
    panel.window.set_size_request(width, request);
    // The overlay is the direct window child. Keep it pinned to the same
    // request as the panel root so decorative overlay hooks cannot let wide
    // children renegotiate the layer surface
    panel.surface.set_size_request(width, -1);
    // Child content sits inside theme-controlled padding and optional section
    // margins, so only the outer shell receives an exact width request
}

pub(in crate::ui::panel) const fn map_keyboard_mode(
    mode: PanelKeyboardInteractivity,
) -> KeyboardMode {
    match mode {
        PanelKeyboardInteractivity::None => KeyboardMode::None,
        PanelKeyboardInteractivity::OnDemand => KeyboardMode::OnDemand,
        PanelKeyboardInteractivity::Exclusive => KeyboardMode::Exclusive,
    }
}

fn resolve_panel_width(config: &Config, monitor: Option<&gdk::Monitor>) -> i32 {
    let requested = config.panel.width.max(1);
    let Some(monitor) = monitor else {
        return requested;
    };
    let geometry = monitor.geometry();
    let available = geometry.width() - (config.panel.margin.left + config.panel.margin.right);
    if available <= 0 {
        return requested;
    }
    // Ratio cap prevents oversized side panels on compact displays
    let ratio_cap = ((available as f32) * PANEL_WIDTH_MONITOR_RATIO_CAP).round() as i32;
    let max_width = available.max(1);
    let min_width = PANEL_WIDTH_MIN.min(max_width);
    let bounded_cap = ratio_cap.clamp(min_width, max_width);
    requested.min(bounded_cap).max(1)
}

fn resolve_panel_height(
    config: &Config,
    monitor: Option<&gdk::Monitor>,
    reserved: Option<Margins>,
) -> Option<i32> {
    let usable_height = usable_panel_height(config, monitor, reserved);
    if let Some(height_override) = config.panel.height_override {
        // Pixel override is still bounded by the current monitor work area
        return Some(
            usable_height
                .map_or(height_override, |usable| height_override.min(usable))
                .max(1),
        );
    }
    let usable_height = usable_height?;
    Some(height_from_percent(usable_height, config.panel.height))
}

fn usable_panel_height(
    config: &Config,
    monitor: Option<&gdk::Monitor>,
    reserved: Option<Margins>,
) -> Option<i32> {
    let monitor = monitor?;
    let geometry = monitor.geometry();
    let mut usable = geometry.height() - (config.panel.margin.top + config.panel.margin.bottom);
    if config.panel.respect_work_area {
        if let Some(reserved) = reserved {
            usable -= reserved.top + reserved.bottom;
        }
    }
    (usable > 0).then_some(usable)
}

fn height_from_percent(usable_height: i32, percent: i32) -> i32 {
    let usable_height = usable_height.max(1);
    let percent = percent.clamp(1, 100);
    let scaled = (i64::from(usable_height) * i64::from(percent) + 50) / 100;
    i32::try_from(scaled).unwrap_or(i32::MAX).max(1)
}

#[cfg(test)]
#[path = "tests/layout.rs"]
mod tests;
