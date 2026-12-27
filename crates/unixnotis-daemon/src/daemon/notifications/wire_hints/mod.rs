//! Bounded deserialization for caller-provided notification hints

mod decode;
mod image_bytes;

use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Signature, Type};

pub(super) use self::image_bytes::WireImageData;

/// Hints decoded without expanding large byte arrays into per-byte dynamic values
#[derive(Debug, Default)]
pub(super) struct WireHints {
    values: HashMap<String, OwnedValue>,
    wire_image_data: Option<WireImageData>,
}

impl WireHints {
    pub(super) fn into_parts(
        self,
    ) -> (
        HashMap<String, OwnedValue>,
        Option<WireImageData>,
        Option<String>,
    ) {
        // Prefer the standard spelling regardless of dictionary iteration order
        let image_path = self
            .values
            .get("image-path")
            .or_else(|| self.values.get("image_path"))
            .and_then(super::payload::owned_to_string);
        (self.values, self.wire_image_data, image_path)
    }
}

impl Type for WireHints {
    fn signature() -> Signature<'static> {
        // This is the standard freedesktop notification hint dictionary
        Signature::from_static_str_unchecked("a{sv}")
    }
}

#[cfg(test)]
#[path = "tests/support.rs"]
mod support;
