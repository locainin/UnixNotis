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
