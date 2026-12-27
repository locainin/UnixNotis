//! Shared session environment policy

use std::fmt;

/// Explicit session variables published to service managers and D-Bus activation
pub const SESSION_ENVIRONMENT_VARIABLES: &[&str] = &[
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_RUNTIME_DIR",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_TYPE",
    "XDG_SESSION_DESKTOP",
    "DBUS_SESSION_BUS_ADDRESS",
];

/// Error returned when an installer shell points at a transient or nonstandard bus
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SessionBusAddressError {
    address: String,
}

impl fmt::Display for SessionBusAddressError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "refusing to persist nonstandard session bus address: {}",
            self.address
        )
    }
}

impl std::error::Error for SessionBusAddressError {}

/// Require the standard per-user bus before persisting an explicit address
///
/// # Errors
///
/// Returns an error when the address does not name `/run/user/<uid>/bus`
pub fn validate_session_bus_address(address: &str, uid: u32) -> Result<(), SessionBusAddressError> {
    let expected = format!("unix:path=/run/user/{uid}/bus");
    if address == expected {
        return Ok(());
    }
    Err(SessionBusAddressError {
        address: address.to_string(),
    })
}
