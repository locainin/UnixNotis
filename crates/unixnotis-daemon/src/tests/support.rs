//! Shared daemon fixtures and process-global test guards

#[path = "signals.rs"]
pub mod signals;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use arc_swap::ArcSwap;
use jiff::Timestamp;
use unixnotis_core::{Config, Notification, NotificationImage, NotificationKey, Urgency};
use zbus::Connection;

use crate::daemon::{DaemonState, DesktopIdentityIndex};
use crate::expire::ExpirationCommand;
use crate::sound::SoundSettings;
use crate::store::NotificationStore;

pub fn notification(summary: &str) -> Notification {
    Notification {
        id: 0,
        generation: 0,
        app_name: "TestApp".to_string(),
        app_icon: String::new(),
        attribution: unixnotis_core::NotificationAttribution::default(),
        attribution_diagnostics: unixnotis_core::AttributionDiagnostics::default(),
        summary: summary.to_string(),
        body: String::new(),
        actions: Vec::new(),
        inline_reply: unixnotis_core::InlineReply::default(),
        inline_reply_policy: unixnotis_core::InlineReplyPolicy::Allow,
        hints: std::collections::HashMap::new(),
        urgency: Urgency::Normal,
        category: None,
        is_transient: false,
        is_resident: false,
        suppress_popup: false,
        card: unixnotis_core::NotificationCard::default(),
        suppress_sound: false,
        image: NotificationImage::default(),
        expire_timeout: 0,
        received_at: Timestamp::now(),
        sender_name: Some(":1.test".to_string()),
        sender_pid: Some(1234),
        sender_start_time: Some(555),
        sender_executable: Some("/usr/bin/test-app".to_string()),
    }
}

pub fn next_cancel_key(
    receiver: &mut tokio::sync::mpsc::UnboundedReceiver<ExpirationCommand>,
) -> NotificationKey {
    // Commit and dismissal send cancellation before returning to the caller
    match receiver.try_recv().expect("expiration command") {
        ExpirationCommand::Cancel { id, generation } => NotificationKey { id, generation },
        ExpirationCommand::Schedule { .. } => panic!("expected a timer cancellation"),
    }
}

pub fn env_lock() -> MutexGuard<'static, ()> {
    // Environment variables are process-global, so all tests that edit them share one lock
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        // A failed subprocess test must not make every later environment test fail
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub async fn daemon_state_for_test(trial_mode: bool) -> Arc<DaemonState> {
    daemon_state_for_test_with_owner(trial_mode, None).await
}

pub async fn daemon_state_for_test_with_owner(
    trial_mode: bool,
    control_owner: Option<&str>,
) -> Arc<DaemonState> {
    // Unrelated notification tests must not compete for fake playback slots
    let mut config = Config::default();
    config.sound.enabled = false;
    daemon_state_for_test_with_config(config, trial_mode, control_owner).await
}

pub async fn daemon_state_for_test_with_config(
    config: Config,
    trial_mode: bool,
    control_owner: Option<&str>,
) -> Arc<DaemonState> {
    // Signal-heavy daemon tests only need a session connection and configured store state
    let connection = Connection::session()
        .await
        .expect("session bus should be available for daemon signal tests");
    let sound = SoundSettings::from_config(&config, None);
    let store = NotificationStore::new_with_state_store(config, None);
    DaemonState::new_with_store(
        connection,
        store,
        sound,
        trial_mode,
        Arc::new(ArcSwap::from_pointee(DesktopIdentityIndex::default())),
        control_owner.map(str::to_owned),
    )
}

pub struct EnvVarGuard {
    name: &'static str,
    previous: Option<std::ffi::OsString>,
}

impl EnvVarGuard {
    pub(super) fn set(name: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
        let previous = std::env::var_os(name);
        std::env::set_var(name, value);
        Self { name, previous }
    }

    pub(super) fn remove(name: &'static str) -> Self {
        let previous = std::env::var_os(name);
        std::env::remove_var(name);
        Self { name, previous }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        // Restore the process environment even when a test panics
        match &self.previous {
            Some(value) => std::env::set_var(self.name, value),
            None => std::env::remove_var(self.name),
        }
    }
}

pub struct TempRoot {
    path: PathBuf,
}

impl TempRoot {
    pub(super) fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "unixnotis-daemon-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp root");
        Self { path }
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn join(&self, path: impl AsRef<Path>) -> PathBuf {
        self.path.join(path)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        // Tests create only project-owned temp roots, so recursive cleanup is safe here
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn install_fake_canberra(root: &TempRoot) {
    use std::os::unix::fs::PermissionsExt;

    let path = root.join("canberra-gtk-play");
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write fake canberra tool");
    let mut permissions = std::fs::metadata(&path)
        .expect("fake canberra metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).expect("make fake canberra executable");
}
