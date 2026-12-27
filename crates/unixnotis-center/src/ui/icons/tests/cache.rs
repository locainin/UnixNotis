use super::{clear_image_key, icon_key_for_path, image_key_matches, set_image_key, IconKey};

fn key(name: &str) -> IconKey {
    IconKey::Name {
        name: name.to_string(),
        size: 24,
        scale: 1,
    }
}

#[gtk::test]
fn image_key_matches_only_the_stored_icon_request() {
    let image = gtk::Image::new();
    let stored = key("network-wireless");
    let different = key("audio-volume-high");

    assert!(!image_key_matches(&image, &stored));
    set_image_key(&image, stored.clone());

    assert!(image_key_matches(&image, &stored));
    assert!(!image_key_matches(&image, &different));
}

#[gtk::test]
fn cleared_image_key_cannot_accept_a_stale_decode_completion() {
    let image = gtk::Image::new();
    let key = key("org.example.Old");

    set_image_key(&image, key.clone());
    assert!(image_key_matches(&image, &key));

    clear_image_key(&image);

    assert!(!image_key_matches(&image, &key));
}

#[gtk::test]
fn image_keys_do_not_survive_the_image_object() {
    let stored = key("network-wireless");
    let old_image = gtk::Image::new();
    set_image_key(&old_image, stored.clone());
    drop(old_image);

    let new_image = gtk::Image::new();
    assert!(!image_key_matches(&new_image, &stored));
}

#[gtk::test]
fn image_key_tracking_evicts_the_oldest_live_request_at_capacity() {
    use gtk::prelude::*;

    // Keep every image alive so dead-reference cleanup cannot mask a missing cap
    let images: Vec<_> = (0..super::MAX_TRACKED_IMAGE_KEYS)
        .map(|_| gtk::Image::new())
        .collect();
    let stored = key("folder");
    super::IMAGE_KEYS.with(|entries| {
        // Seed the full table in one pass to avoid thousands of linear searches
        *entries.borrow_mut() = images
            .iter()
            .map(|image| (image.downgrade(), stored.clone()))
            .collect();
    });
    let newest = gtk::Image::new();
    set_image_key(&newest, stored.clone());
    assert!(!image_key_matches(&images[0], &stored));
    assert!(image_key_matches(&images[1], &stored));
    assert!(image_key_matches(&newest, &stored));
}

#[cfg(unix)]
#[test]
fn file_icon_keys_keep_distinct_non_utf8_paths() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::PathBuf;

    let first = PathBuf::from(OsString::from_vec(vec![b'i', b'c', b'o', b'n', 0x80]));
    let second = PathBuf::from(OsString::from_vec(vec![b'i', b'c', b'o', b'n', 0x81]));

    assert_ne!(
        icon_key_for_path(&first, 24, 1),
        icon_key_for_path(&second, 24, 1)
    );
}
