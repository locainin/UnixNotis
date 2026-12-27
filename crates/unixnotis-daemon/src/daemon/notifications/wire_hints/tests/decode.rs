use std::collections::BTreeMap;

use zbus::wire::Variant;
use zbus::Message;

use super::WireHints;

#[test]
fn standard_image_path_wins_over_a_later_legacy_alias() {
    // Sorted keys put the legacy alias last on the wire
    let hints = BTreeMap::from([
        ("image-path", Variant::from("standard.png")),
        ("image_path", Variant::from("legacy.png")),
    ]);
    let message = Message::method_call("/test", "Notify")
        .build(&hints)
        .expect("hint dictionary");
    let decoded: WireHints = message.body().deserialize().expect("decode hints");

    assert_eq!(decoded.into_parts().2.as_deref(), Some("standard.png"));
}

#[test]
fn progress_hint_reaches_card_construction() {
    for (value, expected) in [
        (Variant::from(42_i32), Some(42)),
        (Variant::from(0_u32), Some(0)),
        (Variant::from(100_u8), Some(100)),
        (Variant::from(-1_i32), None),
        (Variant::from(101_u32), None),
        (Variant::from("ignored"), None),
    ] {
        let message = Message::method_call("/test", "Notify")
            .build(&BTreeMap::from([("value", value)]))
            .expect("hints");
        let decoded: WireHints = message.body().deserialize().expect("decode hints");
        let hints = decoded.into_parts().0;
        assert_eq!(
            hints.get("value").and_then(|v| u8::try_from(v).ok()),
            expected
        );
    }
}
