use super::{HashMap, OwnedVariant, WireHints};

impl From<HashMap<String, OwnedVariant>> for WireHints {
    fn from(values: HashMap<String, OwnedVariant>) -> Self {
        Self {
            values,
            wire_image_data: None,
        }
    }
}
