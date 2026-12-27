use super::super::{
    ImageData, NotificationImage, NotificationVisualRole, MAX_IMAGE_BYTES, MAX_IMAGE_DIMENSION,
};

#[test]
fn image_models_default_to_empty_bounded_payloads() {
    let image = NotificationImage::default();
    assert!(image.badge_icon.is_empty());
    assert_eq!(image.sender_visual_role, NotificationVisualRole::None);
    assert!(image.sender_visual.data.is_empty());
    assert!(image.content_image.data.is_empty());
    assert_eq!(MAX_IMAGE_BYTES, 256 * 1024);
    assert_eq!(MAX_IMAGE_DIMENSION, 256);
    assert_eq!(NotificationImage::retained_byte_limit(), MAX_IMAGE_BYTES);
    assert_eq!(
        NotificationImage::retained_dimension_limit(),
        MAX_IMAGE_DIMENSION
    );
    assert_eq!(ImageData::default().width, 0);
}

#[test]
fn pixel_bytes_keep_the_dbus_array_encoding() {
    use zbus::zvariant::{serialized::Context, to_bytes, Type, LE};
    let context = Context::new_dbus(LE, 0);
    let image = ImageData {
        width: 2,
        height: 1,
        rowstride: 8,
        channels: 4,
        bits_per_sample: 8,
        has_alpha: true,
        data: vec![0, 1, 2, 255, 3, 4, 5, 255],
    };
    let reference = (2, 1, 8, true, 8, 4, image.data.clone());
    let bytes = to_bytes(context, &image).expect("serialize pixels");
    assert_eq!(ImageData::signature().as_str(), "(iiibiiay)");
    assert_eq!(
        bytes.bytes(),
        to_bytes(context, &reference).expect("plain array").bytes()
    );
    let (decoded, length): (ImageData, _) = bytes.deserialize().expect("decode pixels");
    assert_eq!(length, bytes.len());
    assert_eq!(decoded, image);
}
