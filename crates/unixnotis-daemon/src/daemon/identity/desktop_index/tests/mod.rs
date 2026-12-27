mod parsing;
mod scan;

use super::{DesktopIdentityIndex, DesktopRecord};

impl DesktopIdentityIndex {
    // Synthetic records already carry the package decisions under test
    pub(in crate::daemon::identity) fn from_finalized_records(
        records: impl IntoIterator<Item = DesktopRecord>,
    ) -> Self {
        let mut index = Self::default();
        for record in records {
            index.index_desktop_record(record);
        }
        index.build_runtime_indexes();
        index
    }
}
