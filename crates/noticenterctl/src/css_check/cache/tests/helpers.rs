use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::super::model::{CachedDiagnosticSource, CachedParseDiagnostic, CssParseWorkItem};
use super::super::session::run_cached_parse_session;
use crate::css_check::files::Stylesheet;
use crate::css_check::report::CssCheckDiagnostic;

pub(super) use crate::css_check::fixtures::TempDirGuard;

pub(super) fn pause_for_metadata_tick() {
    // Fast file swaps can land in the same timestamp slot on some filesystems
    std::thread::sleep(Duration::from_millis(5));
}

#[cfg(unix)]
pub(super) fn set_file_mtime(path: &Path, modified: SystemTime) {
    use rustix::fs::{utimensat, AtFlags, Timespec, Timestamps, CWD};

    let duration = modified
        .duration_since(UNIX_EPOCH)
        .expect("mtime before unix epoch");
    let timestamp = Timespec {
        tv_sec: duration.as_secs().try_into().expect("mtime seconds fit"),
        tv_nsec: duration.subsec_nanos().into(),
    };
    let times = Timestamps {
        last_access: timestamp,
        last_modification: timestamp,
    };

    // Keeping mtime identical forces the old fast identity to collide
    utimensat(CWD, path, &times, AtFlags::empty()).expect("set file mtime");
}

pub(super) fn parse_diagnostic(message: impl Into<String>) -> Vec<CachedParseDiagnostic> {
    vec![CachedParseDiagnostic {
        source: CachedDiagnosticSource::TopLevel,
        line: Some(1),
        column: Some(1),
        message: message.into(),
        hint: None,
    }]
}

pub(super) fn parse_with_counter(
    invocations: &Cell<usize>,
    work_item: &CssParseWorkItem,
) -> anyhow::Result<Vec<CachedParseDiagnostic>> {
    invocations.set(invocations.get() + 1);
    let contents = fs::read_to_string(&work_item.load_path)?;
    if contents == "clean" {
        return Ok(Vec::new());
    }
    Ok(parse_diagnostic(contents))
}

pub(super) fn validate_with_parser(
    css_files: &[PathBuf],
    config_dir: &Path,
    cache_path: &Path,
    parser: impl FnMut(&CssParseWorkItem) -> anyhow::Result<Vec<CachedParseDiagnostic>>,
) -> anyhow::Result<Vec<CssCheckDiagnostic>> {
    let mut sheets = css_files
        .iter()
        .map(|path| Stylesheet::read(path))
        .collect::<anyhow::Result<Vec<_>>>()?;
    run_cached_parse_session(
        &mut sheets,
        config_dir,
        "$TMP/unixnotis",
        Some(cache_path),
        parser,
    )
}

pub(super) fn validate_with_counter(
    invocations: &Cell<usize>,
    css_files: &[PathBuf],
    config_dir: &Path,
    cache_path: &Path,
) -> anyhow::Result<Vec<CssCheckDiagnostic>> {
    validate_with_parser(css_files, config_dir, cache_path, |work_item| {
        parse_with_counter(invocations, work_item)
    })
}
