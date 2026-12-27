//! Bounded deserialization for caller-provided notification hints

mod decode;
mod image_bytes;

use std::collections::HashMap;

use zbus::wire::{OwnedVariant, Signature, Type};

pub(super) use self::image_bytes::WireImageData;

/// Hints decoded without expanding large byte arrays into per-byte dynamic values
#[derive(Debug, Default)]
pub(super) struct WireHints {
    values: HashMap<String, OwnedVariant>,
    wire_image_data: Option<WireImageData>,
}

impl WireHints {
    pub(super) fn into_parts(
        self,
    ) -> (
        HashMap<String, OwnedVariant>,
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
    const SIGNATURE: &'static Signature = HashMap::<String, OwnedVariant>::SIGNATURE;
}

#[cfg(test)]
#[path = "tests/support.rs"]
mod support;
