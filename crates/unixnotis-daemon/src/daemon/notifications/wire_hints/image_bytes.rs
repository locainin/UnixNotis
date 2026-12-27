//! Allocation-bounded byte-array decoding for optional notification images

use serde::de::Visitor;
use serde::{Deserialize, Deserializer};

use unixnotis_core::{ImageData, NotificationImage};

use super::super::notify_body::{MAX_NOTIFY_WIRE_IMAGE_BYTES, MAX_NOTIFY_WIRE_IMAGE_DIMENSION};

/// Raw image bytes retained only under the D-Bus wire budget
#[derive(Debug, Default)]
pub(super) struct BoundedImageBytes {
    data: Option<Vec<u8>>,
}

/// Validated wire pixels that have not entered the retained notification model
#[derive(Debug)]
pub(in crate::daemon::notifications) struct WireImageData {
    width: u32,
    height: u32,
    rowstride: usize,
    channels: u8,
    data: Vec<u8>,
}

impl WireImageData {
    pub(in crate::daemon::notifications) fn from_parts(
        width: i32,
        height: i32,
        rowstride: i32,
        has_alpha: bool,
        bits_per_sample: i32,
        channels: i32,
        data: Vec<u8>,
    ) -> Option<Self> {
        // Reject metadata before any pixel index is calculated
        if bits_per_sample != 8 {
            return None;
        }
        let width = u32::try_from(width).ok()?;
        let height = u32::try_from(height).ok()?;
        if width == 0
            || height == 0
            || width > MAX_NOTIFY_WIRE_IMAGE_DIMENSION
            || height > MAX_NOTIFY_WIRE_IMAGE_DIMENSION
        {
            return None;
        }
        let channels = u8::try_from(channels).ok()?;
        // The protocol's alpha flag and channel count describe the same pixel layout
        // Reject contradictory metadata rather than guessing how to reinterpret it
        let expected_channels = if has_alpha { 4 } else { 3 };
        if channels != expected_channels {
            return None;
        }
        if data.is_empty() || data.len() > MAX_NOTIFY_WIRE_IMAGE_BYTES {
            return None;
        }

        // The stride must cover every visible pixel in each non-final row
        let width_usize = usize::try_from(width).ok()?;
        let height_usize = usize::try_from(height).ok()?;
        let channels_usize = usize::from(channels);
        let row_bytes = width_usize.checked_mul(channels_usize)?;
        let rowstride = usize::try_from(rowstride).ok()?;
        if rowstride < row_bytes {
            return None;
        }
        // `rowstride` is the distance between consecutive row starts. Padding after
        // the final visible row is not required, so validate through its last pixel
        let required_bytes = (height_usize - 1)
            .checked_mul(rowstride)?
            .checked_add(row_bytes)?;
        if data.len() < required_bytes {
            return None;
        }

        // Extra row padding stays transient and is discarded during output sampling
        Some(Self {
            width,
            height,
            rowstride,
            channels,
            data,
        })
    }

    pub(in crate::daemon::notifications) fn into_storage_image(
        self,
        requested_dimension: u32,
    ) -> Option<ImageData> {
        // Clamp the requested output to the persistent model's dimension policy
        let model_dimension = u32::try_from(NotificationImage::retained_dimension_limit()).ok()?;
        let target_dimension = requested_dimension.min(model_dimension);
        if target_dimension == 0 {
            return None;
        }

        let Self {
            width,
            height,
            rowstride,
            channels,
            data,
        } = self;
        let (target_width, target_height) = target_dimensions(width, height, target_dimension)?;
        let target_pixels = usize::try_from(target_width)
            .ok()?
            .checked_mul(usize::try_from(target_height).ok()?)?;
        let output_len = target_pixels.checked_mul(4)?;
        let channels = usize::from(channels);
        let source_width = usize::try_from(width).ok()?;
        let source_height = usize::try_from(height).ok()?;
        let target_width_usize = usize::try_from(target_width).ok()?;
        let target_height_usize = usize::try_from(target_height).ok()?;
        let packed = width == target_width
            && height == target_height
            && rowstride == source_width * channels
            && data.len() == rowstride * source_height;
        if packed {
            // Reuse an exact RGBA buffer or run the shared packed RGB conversion
            // Extra bytes and row padding must never travel with the notification
            return NotificationImage::normalize_image_data(ImageData {
                width: i32::try_from(width).ok()?,
                height: i32::try_from(height).ok()?,
                rowstride: i32::try_from(rowstride).ok()?,
                has_alpha: channels == 4,
                bits_per_sample: 8,
                channels: i32::try_from(channels).ok()?,
                data,
            });
        }

        // Source dimensions are bounded by from_parts. Compute horizontal samples once
        // for every row, reading only complete pixels from the unpadded source area
        let offsets: Vec<_> = (0..target_width_usize)
            .map(|x| (x * source_width / target_width_usize) * channels)
            .collect();
        let mut rgba = Vec::with_capacity(output_len);
        for y in 0..target_height_usize {
            let start = (y * source_height / target_height_usize).checked_mul(rowstride)?;
            let row = data.get(start..start + source_width * channels)?;
            for &offset in &offsets {
                rgba.extend_from_slice(&row[offset..offset + channels]);
                if channels == 3 {
                    rgba.push(255);
                }
            }
        }

        // The retained validator remains the final model boundary after downsampling
        let width = i32::try_from(target_width).ok()?;
        let height = i32::try_from(target_height).ok()?;
        let rowstride = width.checked_mul(4)?;
        NotificationImage::normalize_image_data(ImageData {
            width,
            height,
            rowstride,
            has_alpha: true,
            bits_per_sample: 8,
            channels: 4,
            data: rgba,
        })
    }
}

impl BoundedImageBytes {
    pub(super) fn into_wire_image(
        self,
        width: i32,
        height: i32,
        rowstride: i32,
        has_alpha: bool,
        bits_per_sample: i32,
        channels: i32,
    ) -> Option<WireImageData> {
        let data = self.data?;
        WireImageData::from_parts(
            width,
            height,
            rowstride,
            has_alpha,
            bits_per_sample,
            channels,
            data,
        )
    }
}

impl<'de> Deserialize<'de> for BoundedImageBytes {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_bytes(BoundedImageBytesVisitor)
    }
}

struct BoundedImageBytesVisitor;

impl Visitor<'_> for BoundedImageBytesVisitor {
    type Value = BoundedImageBytes;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a bounded notification image byte array")
    }

    fn visit_bytes<E: serde::de::Error>(self, bytes: &[u8]) -> Result<Self::Value, E> {
        // zvariant lends the complete byte array, including its checked length
        // Reject excessive input before reserving any owned pixel storage
        Ok(BoundedImageBytes {
            data: (bytes.len() <= MAX_NOTIFY_WIRE_IMAGE_BYTES).then(|| bytes.to_vec()),
        })
    }
}

fn target_dimensions(width: u32, height: u32, target_dimension: u32) -> Option<(u32, u32)> {
    // Preserve source proportions while keeping both output axes within the target
    if width >= height {
        Some((
            target_dimension.min(width),
            scaled_dimension(height, width, target_dimension.min(width)),
        ))
    } else {
        Some((
            scaled_dimension(width, height, target_dimension.min(height)),
            target_dimension.min(height),
        ))
    }
}

fn scaled_dimension(value: u32, source_dimension: u32, target_dimension: u32) -> u32 {
    if source_dimension <= target_dimension {
        return value;
    }
    // Checked arithmetic keeps future limit changes from turning geometry into a wrap
    u64::from(value)
        .checked_mul(u64::from(target_dimension))
        .and_then(|scaled| scaled.checked_div(u64::from(source_dimension)))
        .and_then(|scaled| u32::try_from(scaled).ok())
        .unwrap_or(1)
        .max(1)
}

#[cfg(test)]
#[path = "tests/image_bytes.rs"]
mod tests;
