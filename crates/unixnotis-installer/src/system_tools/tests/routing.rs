use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    // Per-thread routing keeps parallel installer tests independent
    static FAKE_TOOL_BIN: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub(super) fn trusted_system_program_path(program: &str) -> Option<PathBuf> {
    if program.is_empty() || program.contains(std::path::MAIN_SEPARATOR) {
        return None;
    }
    FAKE_TOOL_BIN.with_borrow(|dir| {
        let Some(dir) = dir else {
            return unixnotis_core::util::trusted_system_program_path(program);
        };
        let candidate = dir.join(program);
        executable_file(&candidate).then_some(candidate)
    })
}

fn executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

pub struct FakeToolBinGuard {
    previous: Option<PathBuf>,
}

impl Drop for FakeToolBinGuard {
    fn drop(&mut self) {
        FAKE_TOOL_BIN.with(|fake_bin| {
            *fake_bin.borrow_mut() = self.previous.take();
        });
    }
}

pub fn use_fake_tool_bin(path: &Path) -> FakeToolBinGuard {
    FAKE_TOOL_BIN.with(|fake_bin| {
        let previous = fake_bin.borrow_mut().replace(path.to_path_buf());
        FakeToolBinGuard { previous }
    })
}
