use super::{HashMap, OwnedValue, WireHints};

impl From<HashMap<String, OwnedValue>> for WireHints {
    fn from(values: HashMap<String, OwnedValue>) -> Self {
        Self {
            values,
            wire_image_data: None,
        }
    }
}
