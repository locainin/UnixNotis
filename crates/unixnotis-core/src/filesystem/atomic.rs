//! Durable file replacement that does not follow target symlinks

use rustix::fs::{openat2, renameat_with, unlinkat, AtFlags, Mode, OFlags, RenameFlags};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::descriptor::{contained_resolve_flags, open_parent, sync_directory};
use super::regular::{existing_target_mode, validate_existing_target};

const TEMP_ATTEMPTS: u8 = 16;
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Replace a regular file through an exclusive sibling temporary file
///
/// # Errors
///
/// Returns an error when containment checks fail or the temporary write, synchronization, target
/// validation, rename, or parent-directory synchronization cannot complete
pub fn write_file_atomic(path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
    publish_file_atomic(path, mode, |file| file.write_all(contents))
}

/// Replace a regular file while retaining its current permission bits
///
/// A missing destination receives `default_mode`. Existing special files and links are rejected
/// through the same descriptor-relative checks as [`write_file_atomic`]
///
/// # Errors
///
/// Returns an error when containment checks fail or the temporary write, synchronization, target
/// validation, rename, or parent-directory synchronization cannot complete
pub fn write_file_atomic_preserving_mode(
    path: &Path,
    contents: &[u8],
    default_mode: u32,
) -> io::Result<()> {
    let (parent_fd, file_name) = open_parent(path)?;
    let mode = existing_target_mode(&parent_fd, &file_name)?.unwrap_or(default_mode);
    write_file_atomic_at(&parent_fd, &file_name, mode, RenameFlags::empty(), |file| {
        file.write_all(contents)
    })
}

pub(super) fn publish_file_atomic(
    path: &Path,
    mode: u32,
    write_payload: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    let (parent_fd, file_name) = open_parent(path)?;
    validate_target(&parent_fd, &file_name)?;
    write_file_atomic_at(
        &parent_fd,
        &file_name,
        mode,
        RenameFlags::empty(),
        write_payload,
    )
}

fn write_file_atomic_at(
    parent_fd: &OwnedFd,
    file_name: &OsString,
    mode: u32,
    flags: RenameFlags,
    write_payload: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    // Leave room for the unique suffix even when the destination fills NAME_MAX
    let prefix = OsString::from("unixnotis");
    let candidates = temp_candidates(&prefix);
    let (temp_name, mut temp_file) = reserve_temp(parent_fd, candidates, mode)?;

    if let Err(error) =
        write_payload(&mut temp_file).and_then(|()| set_mode_and_sync(&temp_file, mode))
    {
        drop(temp_file);
        let _ = unlinkat(parent_fd, &temp_name, AtFlags::empty());
        return Err(error);
    }
    drop(temp_file);

    // A second check catches target swaps made while the payload was written
    if let Err(error) = validate_target(parent_fd, file_name) {
        let _ = unlinkat(parent_fd, &temp_name, AtFlags::empty());
        return Err(error);
    }
    if let Err(error) = renameat_with(parent_fd, &temp_name, parent_fd, file_name, flags) {
        let _ = unlinkat(parent_fd, &temp_name, AtFlags::empty());
        return Err(error.into());
    }
    sync_directory(parent_fd)
}

/// Publish a complete regular file without replacing an existing path
///
/// # Errors
///
/// Returns an error when the parent cannot be opened securely, the destination already has an
/// unsafe shape, or writing and synchronizing the new file fails
pub fn write_file_if_missing(path: &Path, contents: &[u8], mode: u32) -> io::Result<bool> {
    create_if_missing_with(path, mode, |file| file.write_all(contents))
}

fn create_if_missing_with(
    path: &Path,
    mode: u32,
    write_payload: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<bool> {
    let (parent_fd, file_name) = open_parent(path)?;
    if existing_target_mode(&parent_fd, &file_name)?.is_some() {
        return Ok(false);
    }

    // A competing writer can win after the initial check. Publish only after syncing the
    // complete payload so a failed first launch cannot leave a partial config or helper
    match write_file_atomic_at(
        &parent_fd,
        &file_name,
        mode,
        RenameFlags::NOREPLACE,
        write_payload,
    ) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            validate_existing_target(&parent_fd, &file_name)?;
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

fn validate_target(parent_fd: &OwnedFd, file_name: &OsString) -> io::Result<()> {
    existing_target_mode(parent_fd, file_name).map(|_mode| ())
}

pub(super) fn temp_candidates(file_name: &OsString) -> impl Iterator<Item = OsString> + '_ {
    (0..TEMP_ATTEMPTS).map(move |attempt| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut name = OsString::from(".");
        name.push(file_name);
        name.push(format!(
            ".{}.{nanos}.{counter}.{attempt}.tmp",
            std::process::id()
        ));
        name
    })
}

fn reserve_temp(
    parent_fd: &OwnedFd,
    candidates: impl IntoIterator<Item = OsString>,
    mode: u32,
) -> io::Result<(OsString, fs::File)> {
    for name in candidates {
        match openat2(
            parent_fd,
            &name,
            OFlags::WRONLY
                .union(OFlags::CLOEXEC)
                .union(OFlags::CREATE)
                .union(OFlags::EXCL),
            file_mode(mode),
            contained_resolve_flags(),
        ) {
            Ok(fd) => return Ok((name, fs::File::from(fd))),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "unable to reserve an exclusive temporary file",
    ))
}

fn set_mode_and_sync(file: &fs::File, mode: u32) -> io::Result<()> {
    // Mode is fixed before publication so readers never observe broad temporary permissions
    file.set_permissions(fs::Permissions::from_mode(mode & 0o777))?;
    file.sync_all()
}

const fn file_mode(mode: u32) -> Mode {
    Mode::from_raw_mode(mode & 0o777)
}

#[cfg(test)]
#[path = "tests/atomic.rs"]
mod tests;
