//! Battery reader tests

use super::read_battery_from;
use std::fs;
use std::path::Path;

#[test]
fn battery_energy_values_are_weighted_by_full_capacity() {
    let temp = tempfile::tempdir().expect("battery fixture");
    write_device(
        temp.path(),
        "BAT0",
        &[
            ("type", "Battery"),
            ("present", "1"),
            ("energy_now", "30"),
            ("energy_full", "60"),
        ],
    );
    write_device(
        temp.path(),
        "BAT1",
        &[
            ("type", "Battery"),
            ("present", "1"),
            ("energy_now", "10"),
            ("energy_full", "40"),
        ],
    );

    let percent = read_battery_from(temp.path()).expect("battery percent missing");

    assert_eq!(percent, "40%");
}

#[test]
fn battery_mixed_units_fall_back_to_reported_capacity() {
    let temp = tempfile::tempdir().expect("battery fixture");
    write_device(
        temp.path(),
        "BAT0",
        &[
            ("type", "Battery"),
            ("present", "1"),
            ("energy_now", "30"),
            ("energy_full", "60"),
            ("capacity", "60"),
        ],
    );
    write_device(
        temp.path(),
        "BAT1",
        &[
            ("type", "Battery"),
            ("present", "1"),
            ("charge_now", "10"),
            ("charge_full", "40"),
            ("capacity", "25"),
        ],
    );

    let percent = read_battery_from(temp.path()).expect("battery percent missing");

    assert_eq!(percent, "43%");
}

#[test]
fn battery_reader_skips_devices_reported_as_absent() {
    let temp = tempfile::tempdir().expect("battery fixture");
    write_device(
        temp.path(),
        "BAT0",
        &[
            ("type", "Battery"),
            ("present", "0"),
            ("energy_now", "30"),
            ("energy_full", "60"),
        ],
    );

    assert!(read_battery_from(temp.path()).is_none());
}

#[test]
fn charge_and_capacity_only_packs_both_contribute() {
    let temp = tempfile::tempdir().expect("battery fixture");
    write_device(
        temp.path(),
        "BAT0",
        &[
            ("type", "Battery"),
            ("charge_now", "3"),
            ("charge_full", "4"),
        ],
    );
    write_device(
        temp.path(),
        "BAT1",
        &[("type", "Battery"), ("capacity", "25")],
    );
    assert_eq!(read_battery_from(temp.path()).as_deref(), Some("50%"));
}

#[test]
fn peripheral_batteries_do_not_change_laptop_charge() {
    let temp = tempfile::tempdir().expect("battery fixture");
    write_device(
        temp.path(),
        "BAT0",
        &[("type", "Battery"), ("capacity", "81")],
    );
    write_device(
        temp.path(),
        "mouse",
        &[("type", "Battery"), ("scope", "Device"), ("capacity", "17")],
    );
    assert_eq!(read_battery_from(temp.path()).as_deref(), Some("81%"));
}

#[test]
fn charge_above_design_capacity_stays_bounded() {
    let temp = tempfile::tempdir().expect("battery fixture");
    write_device(
        temp.path(),
        "BAT0",
        &[
            ("type", "Battery"),
            ("energy_now", "18446744073709551615"),
            ("energy_full", "18446744073709551614"),
        ],
    );
    assert_eq!(read_battery_from(temp.path()).as_deref(), Some("100%"));
}

fn write_device(root: &Path, name: &str, entries: &[(&str, &str)]) {
    let device_path = root.join(name);
    fs::create_dir_all(&device_path).expect("device directory creation failed");
    for (file, contents) in entries {
        fs::write(device_path.join(file), contents).expect("device file write failed");
    }
}
