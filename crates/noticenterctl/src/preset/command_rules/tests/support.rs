use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn validate_command_paths_in_config_bytes(
    config_dir: &std::path::Path,
    config_bytes: &[u8],
    mode_label: &str,
) -> anyhow::Result<()> {
    let config = unixnotis_core::Config::parse(std::str::from_utf8(config_bytes)?)?;
    super::super::validate_config_command_paths_stay_in_root(config_dir, &config, mode_label)
}

static TEST_TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

pub(super) fn temp_root(name: &str) -> PathBuf {
    // Unique paths keep lexical path checks stable under parallel test runs
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock moved backwards")
        .as_nanos();
    let serial = TEST_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "unixnotis-preset-command-rules-{name}-{stamp}-{serial}"
    ))
}
