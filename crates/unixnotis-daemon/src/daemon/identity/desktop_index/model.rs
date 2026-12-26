//! Indexed desktop records and executable evidence

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use super::super::executable::FileIdentity;
use super::names::normalize_name;
use super::provenance::{InstallProvenance, PackageOwnershipCache};

#[derive(Debug, Clone)]
pub(in crate::daemon::identity) struct LaunchSpec {
    /// Program named directly by the desktop entry after wrapper normalization
    pub(in crate::daemon::identity) declared_executable: FileIdentity,
    /// Program expected to remain after a validated package launcher exits through `exec`
    pub(in crate::daemon::identity) runtime_executable: FileIdentity,
    pub(in crate::daemon::identity) arguments: Vec<LaunchArgument>,
    pub(in crate::daemon::identity) environment: Vec<(Vec<u8>, Vec<u8>)>,
    pub(in crate::daemon::identity) wrappers: Vec<LaunchWrapper>,
    pub(in crate::daemon::identity) package_launcher: Option<PackageLauncherBinding>,
    pub(in crate::daemon::identity) literal_files_are_system_managed: bool,
}

/// Immutable relationship between a protected launcher and its literal runtime target
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) struct PackageLauncherBinding {
    pub(in crate::daemon::identity) launcher_path: PathBuf,
    pub(in crate::daemon::identity) launcher_identity: FileIdentity,
    pub(in crate::daemon::identity) launcher_digest: [u8; 32],
    pub(in crate::daemon::identity) target_path: PathBuf,
    pub(in crate::daemon::identity) target_identity: FileIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) enum LaunchArgument {
    Literal(LiteralArgument),
    FieldCode(FieldCode),
    OptionalIcon { name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) struct LiteralArgument {
    pub(in crate::daemon::identity) value: Vec<u8>,
    pub(in crate::daemon::identity) file: Option<(PathBuf, FileIdentity)>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(in crate::daemon::identity) enum FieldCode {
    File,
    Files,
    Url,
    Urls,
}

/// Wrapper programs removed before application identity is evaluated
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) enum LaunchWrapper {
    Env,
}

/// Evidence that establishes which application a desktop record launches
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) enum LaunchAuthority {
    DedicatedExecutable,
    ProtectedPayload,
    DynamicOnly,
    Ambiguous,
}

/// Positive launch identity retained for diagnostics and candidate ranking
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) enum VerifiedLaunch {
    DedicatedExecutable,
    PackageLauncherTarget,
    ProtectedPayload,
}

/// Stable reason for a launch decision that cannot authenticate the claim
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) enum LaunchFailure {
    MissingSenderEvidence,
    MissingCommandLine,
    UnstructuredCommandLine,
    EmptyContractNeedsCommandLine,
    UnsupportedWrapper,
    LauncherBindingChanged,
    AmbiguousDesktopAssociation,
    DynamicOnlyContract,
    ExecutableMismatch,
    ProtectedPayloadMismatch,
    RequiredArgumentMismatch,
    DesktopClaimMismatch,
    NoDesktopCandidate,
}

/// Three-way launch result keeps missing evidence distinct from contradiction
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::daemon::identity) enum LaunchVerification {
    Verified(VerifiedLaunch),
    InsufficientEvidence(LaunchFailure),
    DefinitiveMismatch(LaunchFailure),
}

#[derive(Debug, Clone)]
pub(in crate::daemon::identity) struct DesktopRecord {
    pub(in crate::daemon::identity) id: String,
    pub(in crate::daemon::identity) display_name: String,
    pub(in crate::daemon::identity) badge_icon: String,
    pub(in crate::daemon::identity) desktop_path: Option<PathBuf>,
    pub(in crate::daemon::identity) declared_executable_path: Option<PathBuf>,
    pub(in crate::daemon::identity) declared_executable_identity: Option<FileIdentity>,
    pub(in crate::daemon::identity) runtime_executable_path: Option<PathBuf>,
    pub(in crate::daemon::identity) runtime_executable_identity: Option<FileIdentity>,
    pub(in crate::daemon::identity) desktop_identity: Option<FileIdentity>,
    pub(in crate::daemon::identity) desktop_provenance: InstallProvenance,
    pub(in crate::daemon::identity) declared_executable_provenance: InstallProvenance,
    pub(in crate::daemon::identity) runtime_executable_provenance: InstallProvenance,
    pub(in crate::daemon::identity) system_origin: bool,
    pub(in crate::daemon::identity) system_association: bool,
    pub(in crate::daemon::identity) association_eligible: bool,
    pub(in crate::daemon::identity) launch_spec: Option<LaunchSpec>,
    pub(in crate::daemon::identity) names: HashSet<String>,
}

impl DesktopRecord {
    pub(in crate::daemon::identity) fn claim_matches(&self, claim: &str) -> bool {
        // Normalized aliases cover desktop names without trusting free-form display text
        self.names.contains(&normalize_name(claim))
    }
}

/// Canonical identity shared by equivalent desktop-entry aliases
#[derive(Debug, Clone)]
pub(in crate::daemon::identity) struct DesktopApplicationFamily {
    pub(in crate::daemon::identity) canonical_id: String,
    pub(in crate::daemon::identity) executable_identity: FileIdentity,
    pub(in crate::daemon::identity) records: Vec<usize>,
    pub(in crate::daemon::identity) names: HashSet<String>,
    pub(in crate::daemon::identity) system_origin: bool,
    pub(in crate::daemon::identity) system_association: bool,
    pub(in crate::daemon::identity) install_provenance: InstallProvenance,
    pub(in crate::daemon::identity) protected_payloads: Vec<(usize, u64, u64)>,
}

#[derive(Debug, Default)]
pub struct DesktopIdentityIndex {
    pub(super) records: Vec<DesktopRecord>,
    pub(super) families: Vec<DesktopApplicationFamily>,
    pub(super) family_by_record: Vec<Option<usize>>,
    pub(super) by_id: HashMap<String, Vec<usize>>,
    pub(super) by_identity: HashMap<(u64, u64), Vec<usize>>,
    pub(super) by_name: HashMap<String, Vec<usize>>,
    pub(super) system_brand_names: HashSet<String>,
    // Protected brand keys point directly to records instead of rescanning all desktop entries
    pub(super) system_brand_records: HashMap<String, Vec<usize>>,
    pub(super) communication_desktop_ids: HashSet<String>,
    pub(in crate::daemon::identity) trusted_relays: Vec<ExecutableIdentity>,
    pub(in crate::daemon::identity) trusted_portals: Vec<ExecutableIdentity>,
    pub(super) package_ownership: Arc<PackageOwnershipCache>,
}

impl DesktopIdentityIndex {
    pub(in crate::daemon) fn desktop_id_has_communication_role(&self, desktop_id: &str) -> bool {
        // Wire hints commonly carry mixed case or a trailing .desktop suffix
        let normalized = super::names::normalize_desktop_id(desktop_id);
        self.communication_desktop_ids.contains(&normalized) && self.by_id.contains_key(&normalized)
    }
}

#[derive(Debug, Clone)]
pub(in crate::daemon::identity) struct ExecutableIdentity {
    pub(in crate::daemon::identity) path: PathBuf,
    pub(in crate::daemon::identity) identity: FileIdentity,
}
