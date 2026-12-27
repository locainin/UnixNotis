//! Turn bounded notification pixels into a GTK texture without reformatting them

use gtk::{gdk, glib, prelude::*};
use unixnotis_core::ImageData;

#[must_use]
pub fn image_texture(data: &ImageData) -> Option<gdk::Texture> {
    let stride = data.texture_stride()?;
    let format = match data.channels {
        3 => gdk::MemoryFormat::R8g8b8,
        4 => gdk::MemoryFormat::R8g8b8a8,
        _ => return None,
    };
    // A texture may outlive the view. Copy only the validated rows into GTK storage
    let len = stride.checked_mul(usize::try_from(data.height).ok()?)?;
    let bytes = glib::Bytes::from(&data.data[..len]);
    Some(gdk::MemoryTexture::new(data.width, data.height, format, &bytes, stride).upcast())
}

#[cfg(test)]
#[path = "tests/pixels.rs"]
mod tests;
