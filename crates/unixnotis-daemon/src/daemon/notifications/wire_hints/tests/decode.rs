use std::collections::BTreeMap;

use zbus::zvariant::Value;
use zbus::Message;

use super::WireHints;

#[test]
fn standard_image_path_wins_over_a_later_legacy_alias() {
    // Sorted keys put the legacy alias last on the wire
    let hints = BTreeMap::from([
        ("image-path", Value::from("standard.png")),
        ("image_path", Value::from("legacy.png")),
    ]);
    let message = Message::method("/test", "Notify")
        .expect("method")
        .build(&hints)
        .expect("hint dictionary");
    let decoded: WireHints = message.body().deserialize().expect("decode hints");

    assert_eq!(decoded.into_parts().2.as_deref(), Some("standard.png"));
}

#[test]
fn progress_hint_reaches_card_construction() {
    for (value, expected) in [
        (Value::from(42_i32), Some(42)),
        (Value::from(0_u32), Some(0)),
        (Value::from(100_u8), Some(100)),
        (Value::from(-1_i32), None),
        (Value::from(101_u32), None),
        (Value::from("ignored"), None),
    ] {
        let message = Message::method("/test", "Notify")
            .expect("method")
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
