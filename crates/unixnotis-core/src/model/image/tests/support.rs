use zbus::wire::{OwnedVariant, Structure, Variant};

pub(in crate::model::image) fn string_value(value: &str) -> OwnedVariant {
    Variant::from(value)
        .try_into()
        .expect("string value should convert")
}

pub(in crate::model::image) fn image_data_value(
    width: i32,
    height: i32,
    rowstride: i32,
    has_alpha: bool,
    bits_per_sample: i32,
    channels: i32,
    data: Vec<u8>,
) -> OwnedVariant {
    // Notification image-data is the standard (iiibiiay) D-Bus structure
    let structure = Structure::from((
        width,
        height,
        rowstride,
        has_alpha,
        bits_per_sample,
        channels,
        data,
    ));
    Variant::from(structure)
        .try_into()
        .expect("image structure should convert")
}
