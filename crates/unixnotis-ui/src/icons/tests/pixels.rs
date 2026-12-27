use super::*;

#[gtk::test]
fn padded_rgb_keeps_row_boundaries_and_opaque_pixels() {
    let data = ImageData {
        width: 1,
        height: 2,
        rowstride: 4,
        bits_per_sample: 8,
        channels: 3,
        has_alpha: false,
        data: vec![12, 12, 12, 91, 42, 42, 42, 92],
    };
    let texture = image_texture(&data).expect("padded RGB");
    let mut out = [0; 8];
    texture.download(&mut out, 4);
    assert_eq!(out, [12, 12, 12, 255, 42, 42, 42, 255]);
}

#[gtk::test]
fn invalid_rasters_never_reach_gtk() {
    let mut data = ImageData {
        width: 2,
        height: 1,
        rowstride: 0,
        bits_per_sample: 8,
        channels: 4,
        has_alpha: true,
        data: vec![0; 8],
    };
    assert!(image_texture(&data).is_some());
    data.data.pop();
    assert!(image_texture(&data).is_none());
    data.width = 257;
    data.data.resize(257 * 4, 0);
    assert!(image_texture(&data).is_none());
}
