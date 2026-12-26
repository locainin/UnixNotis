//! Toggle icon resolution helpers
//!
//! Keeps icon fallback policy focused and testable away from widget lifecycle code

use unixnotis_core::ToggleWidgetConfig;

/// Resolves the icon name for a toggle while keeping fallback semantics
/// inside the same domain as the toggle kind
pub(super) fn resolve_toggle_icon_name(config: &ToggleWidgetConfig) -> String {
    // Empty and whitespace-only values are treated the same
    let requested = config.icon.trim();

    // Empty configured icons still get a stable generic symbol
    if requested.is_empty() {
        return "applications-system-symbolic".to_string();
    }

    // Display can be unavailable during early startup windows
    let Some(display) = gtk::gdk::Display::default() else {
        return requested.to_string();
    };
    let theme = gtk::IconTheme::for_display(&display);
    // Only airplane requests prefer symbolic flightmode icons over a matching theme icon
    let airplane = contains_token(requested, "airplane");
    let available = theme.has_icon(requested);
    if available && !airplane {
        return requested.to_owned();
    }
    let kind = infer_toggle_icon_kind(config, requested);
    if airplane && kind == ToggleIconKind::Airplane {
        if let Some(preferred) = FLIGHT_ICONS.iter().find(|icon| theme.has_icon(icon)) {
            return (*preferred).to_owned();
        }
    }
    if available {
        return requested.to_owned();
    }
    if !requested.ends_with("-symbolic") {
        let symbolic = format!("{requested}-symbolic");
        if theme.has_icon(&symbolic) {
            return symbolic;
        }
    }

    // Try semantic matches before generic symbols in themes with limited coverage
    toggle_icon_fallbacks(kind)
        .iter()
        .chain(COMMON_ICONS)
        .find(|icon| theme.has_icon(icon))
        .copied()
        .unwrap_or(requested)
        .to_owned()
}

const FLIGHT_ICONS: &[&str] = &[
    "network-flightmode-on-symbolic",
    "network-flightmode-off-symbolic",
    "network-flightmode-on",
    "flightmode-on",
];

const COMMON_ICONS: &[&str] = &[
    "applications-system-symbolic",
    "preferences-system-symbolic",
    "network-wireless-symbolic",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ToggleIconKind {
    Wifi,
    Bluetooth,
    Airplane,
    Night,
    Unknown,
}

fn infer_toggle_icon_kind(config: &ToggleWidgetConfig, requested: &str) -> ToggleIconKind {
    let sources = [
        config.kind.as_deref().unwrap_or_default(),
        &config.label,
        requested,
    ];
    // Bluetooth names can also contain "wireless", so priority matters
    for (kind, tokens) in [
        (ToggleIconKind::Bluetooth, &["bluetooth", "bluez"][..]),
        (
            ToggleIconKind::Airplane,
            &["airplane", "flightmode", "flight-mode", "flight_mode"],
        ),
        (ToggleIconKind::Night, &["night", "sunset", "gamma"]),
        (ToggleIconKind::Wifi, &["wifi", "wi-fi", "wireless", "wlan"]),
    ] {
        if sources
            .iter()
            .any(|source| tokens.iter().any(|token| contains_token(source, token)))
        {
            return kind;
        }
    }
    ToggleIconKind::Unknown
}

fn contains_token(source: &str, token: &str) -> bool {
    // Static ASCII tokens also match compound names such as network-flightmode-on
    source
        .as_bytes()
        .windows(token.len())
        .any(|part| part.eq_ignore_ascii_case(token.as_bytes()))
}

const fn toggle_icon_fallbacks(kind: ToggleIconKind) -> &'static [&'static str] {
    // Keep candidate ordering deterministic so icon selection remains predictable
    match kind {
        ToggleIconKind::Wifi => &[
            // Prefer explicit signal and connected names before generic fallbacks
            "network-wireless-signal-excellent-symbolic",
            "network-wireless-signal-good-symbolic",
            "network-wireless-symbolic",
            "network-wireless-connected-symbolic",
            "network-wireless-signal-excellent",
            "network-wireless",
            "network-workgroup-symbolic",
            "network-workgroup",
        ],
        ToggleIconKind::Bluetooth => &[
            // Cover Adwaita, Breeze, and mixed custom themes
            "bluetooth-active-symbolic",
            "bluetooth-symbolic",
            "network-bluetooth-symbolic",
            "network-wireless-bluetooth-symbolic",
            "network-bluetooth",
            "preferences-system-bluetooth-activated-symbolic",
            "preferences-system-bluetooth-symbolic",
            "preferences-bluetooth-symbolic",
            "preferences-system-bluetooth",
            "bluetooth",
        ],
        ToggleIconKind::Airplane => &[
            // Prefer symbolic names first so tinting matches other toggle icons
            "airplane-mode-symbolic",
            "airplane-mode-disabled-symbolic",
            "network-flightmode-on-symbolic",
            "network-flightmode-off-symbolic",
            "route-transit-airplane-symbolic",
            "xsi-airplane-symbolic",
            "network-wireless-offline-symbolic",
            "xsi-network-wireless-offline-symbolic",
            // Fallback to non-symbolic flightmode names used by Breeze-like themes
            "network-flightmode-on",
            "network-flightmode-off",
            "flightmode-on",
            "flightmode-off",
            "transport-mode-flight",
            "airplane-mode",
            "airplane",
            // Last semantic symbol before generic cross-kind fallback
            "network-wireless-disabled-symbolic",
        ],
        ToggleIconKind::Night => &[
            // Keep night icon semantics close to moon/brightness symbols
            "weather-clear-night-symbolic",
            "weather-clear-night",
            "display-brightness-symbolic",
            "display-brightness",
            "preferences-system-symbolic",
            "preferences-system",
        ],
        ToggleIconKind::Unknown => &[],
    }
}

#[cfg(test)]
#[path = "tests/icons.rs"]
mod tests;
