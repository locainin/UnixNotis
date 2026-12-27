//! Apply validated edits without replacing the notification store or its scheduler

use std::path::Path;
use std::sync::Arc;

use tokio::sync::mpsc;
use tracing::{info, warn};
use unixnotis_core::{file_watch::start_config_watcher, Config};

use super::DaemonState;
use crate::sound::SoundSettings;

impl DaemonState {
    pub(crate) async fn watch_config(&self, path: &Path) {
        // Coalesce changes during a slow load. Only one reader can publish a new policy
        let (tx, mut changes) = mpsc::channel(1);
        let _watch = match start_config_watcher(path, move || {
            let _ = tx.try_send(());
        }) {
            Ok(watch) => watch,
            Err(error) => {
                warn!(?error, "daemon config watcher is unavailable");
                return;
            }
        };
        // Startup can wait for Wayland and D-Bus. Reconcile any edits made before registration
        if path.exists() {
            self.reload_config(path).await;
        }
        while changes.recv().await.is_some() {
            self.reload_config(path).await;
        }
    }

    pub(super) async fn reload_config(&self, path: &Path) {
        let path = path.to_owned();
        let previous_sound = self.store.lock().await.sound_config().clone();
        let loaded = tokio::task::spawn_blocking(move || {
            let config = Config::load_from_path(&path)?;
            // Keep the backend, open audio files and throttle across unrelated edits
            let sound = (config.sound != previous_sound)
                .then(|| SoundSettings::from_config(&config, Some(&path)));
            Ok::<_, unixnotis_core::ConfigError>((config, sound))
        })
        .await;
        let (config, sound) = match loaded {
            Ok(Ok(loaded)) => loaded,
            Ok(Err(error)) => {
                warn!(
                    reason = error.shareable_summary(),
                    "keeping previous daemon config"
                );
                return;
            }
            Err(error) => {
                warn!(?error, "daemon config reload task failed");
                return;
            }
        };

        let history_changed = {
            let mut store = self.store.lock().await;
            if let Some(sound) = sound {
                self.sound.store(Arc::new(sound));
            }
            store.apply_config(config)
        };
        if history_changed {
            if let Err(error) = self.publish_snapshot_invalidated().await {
                warn!(?error, "failed to invalidate trimmed history");
            }
            if let Err(error) = self.publish_state_changed().await {
                warn!(?error, "failed to publish updated history count");
            }
        }
        info!("daemon configuration reloaded");
    }
}
