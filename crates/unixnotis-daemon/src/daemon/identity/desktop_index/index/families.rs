//! Application-family construction and canonical identity selection

use std::collections::HashMap;

use super::super::super::executable::FileIdentity;
use super::super::model::{
    DesktopApplicationFamily, DesktopIdentityIndex, DesktopRecord, LaunchArgument,
};
use super::super::names::normalize_desktop_id;

impl DesktopIdentityIndex {
    pub(in crate::daemon::identity) fn family_for_record(
        &self,
        record: &DesktopRecord,
    ) -> Option<&DesktopApplicationFamily> {
        self.families.get(self.family_index_for_record(record)?)
    }

    pub(in crate::daemon::identity) fn family_index_for_record(
        &self,
        record: &DesktopRecord,
    ) -> Option<usize> {
        let record_index = self
            .records
            .iter()
            .position(|candidate| std::ptr::eq(candidate, record))?;
        self.family_by_record.get(record_index).copied().flatten()
    }

    pub(in crate::daemon::identity) fn canonical_id_for_record<'record>(
        &'record self,
        record: &'record DesktopRecord,
    ) -> &'record str {
        self.family_for_record(record)
            .map_or(record.id.as_str(), |family| family.canonical_id.as_str())
    }

    pub(in crate::daemon::identity) fn canonical_record_for_record<'record>(
        &'record self,
        record: &'record DesktopRecord,
    ) -> &'record DesktopRecord {
        let Some(family) = self.family_for_record(record) else {
            return record;
        };
        family
            .records
            .iter()
            .filter_map(|index| self.records.get(*index))
            .find(|candidate| {
                normalize_desktop_id(&candidate.id) == normalize_desktop_id(&family.canonical_id)
            })
            .unwrap_or(record)
    }

    pub(in crate::daemon::identity) fn records_share_family(
        &self,
        left: &DesktopRecord,
        right: &DesktopRecord,
    ) -> bool {
        match (
            self.family_index_for_record(left),
            self.family_index_for_record(right),
        ) {
            (Some(left), Some(right)) => left == right,
            _ => std::ptr::eq(left, right),
        }
    }

    pub(in crate::daemon::identity) fn records_form_one_application_family(
        &self,
        identity: FileIdentity,
        system_origin: bool,
    ) -> bool {
        // The executable index already carries the record positions needed for family lookup
        let mut families = self
            .by_identity
            .get(&(identity.device, identity.inode))
            .into_iter()
            .flatten()
            .filter(|&&position| self.records[position].system_origin == system_origin)
            .filter_map(|&position| self.family_by_record[position]);
        let Some(first) = families.next() else {
            return false;
        };
        families.all(|family| family == first)
    }

    /// Build both runtime indexes once, after package validation has settled launcher targets
    pub(in crate::daemon::identity) fn build_runtime_indexes(&mut self) {
        debug_assert!(
            self.by_identity.is_empty() && self.family_by_record.is_empty(),
            "runtime indexes must be built once after package ownership is resolved"
        );
        self.family_by_record.reserve(self.records.len());
        // Keep candidate order stable within each file and discard the buckets after construction
        let mut by_file = HashMap::<_, Vec<usize>>::new();
        for (index, record) in self.records.iter().enumerate() {
            let Some(identity) = record.runtime_executable_identity else {
                self.family_by_record.push(None);
                continue;
            };
            let key = (identity.device, identity.inode);
            // Only a reproducible launch contract can identify an executable sender
            if record.association_eligible {
                self.by_identity.entry(key).or_default().push(index);
            }

            // Unknown ownership never establishes equivalence, even for the same file
            let candidates = record
                .runtime_executable_provenance
                .is_known()
                .then(|| by_file.entry(key).or_default());
            let family = index_application_family(&mut self.families, record, index, candidates);
            self.family_by_record.push(Some(family));
        }
    }
}

fn index_application_family(
    families: &mut Vec<DesktopApplicationFamily>,
    record: &DesktopRecord,
    record_index: usize,
    candidates: Option<&mut Vec<usize>>,
) -> usize {
    let protected_payloads = protected_payload_signature(record);
    let family_index = candidates.as_ref().and_then(|indices| {
        indices.iter().copied().find(|&index| {
            let family = &families[index];
            family.system_origin == record.system_origin
                && family.system_association == record.system_association
                && family
                    .install_provenance
                    .same_application_source(&record.runtime_executable_provenance)
                && family.protected_payloads == protected_payloads
                && family_names_are_compatible(family, record)
        })
    });

    if let Some(family_index) = family_index {
        let family = &mut families[family_index];
        family.records.push(record_index);
        family.names.extend(record.names.iter().cloned());
        if canonical_id_precedes(&record.id, &family.canonical_id) {
            family.canonical_id.clone_from(&record.id);
        }
        return family_index;
    }

    let family_index = families.len();
    if let Some(candidates) = candidates {
        candidates.push(family_index);
    }
    families.push(DesktopApplicationFamily {
        canonical_id: record.id.clone(),
        records: vec![record_index],
        names: record.names.clone(),
        system_origin: record.system_origin,
        system_association: record.system_association,
        install_provenance: record.runtime_executable_provenance.clone(),
        protected_payloads,
    });
    family_index
}

fn protected_payload_signature(record: &DesktopRecord) -> Vec<(usize, u64, u64)> {
    record
        .launch_spec
        .iter()
        .flat_map(|spec| spec.arguments.iter().enumerate())
        .filter_map(|(position, argument)| {
            let LaunchArgument::Literal(literal) = argument else {
                return None;
            };
            let (_path, identity) = literal.file.as_ref()?;
            (!literal.value.starts_with(b"-")).then_some((
                position,
                identity.device,
                identity.inode,
            ))
        })
        .collect()
}

fn family_names_are_compatible(family: &DesktopApplicationFamily, record: &DesktopRecord) -> bool {
    if family.names.iter().any(|name| record.names.contains(name)) {
        return true;
    }
    let family_id = normalize_desktop_id(&family.canonical_id);
    let record_id = normalize_desktop_id(&record.id);
    id_is_alias_of(&family_id, &record_id)
}

fn id_is_alias_of(left: &str, right: &str) -> bool {
    left == right
        || left
            .strip_prefix(right)
            .is_some_and(|suffix| suffix.starts_with('.'))
        || right
            .strip_prefix(left)
            .is_some_and(|suffix| suffix.starts_with('.'))
}

fn canonical_id_precedes(candidate: &str, current: &str) -> bool {
    let candidate = normalize_desktop_id(candidate);
    let current = normalize_desktop_id(current);
    (candidate.len(), candidate.as_str()) < (current.len(), current.as_str())
}
