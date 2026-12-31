//! One change at a time, across the app, the command line tool and a second copy of either.
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

use super::{compatibility::reject_symlink_ancestors, thunderstore_client::get_app_data_dir};
use crate::error::AppResult;

/// Held while files change. macOS releases it when the process ends, even after a crash.
pub struct OperationLock {
    _file: File,
}

/// `None` means that another Macheim process is changing something right now.
pub fn try_acquire() -> AppResult<Option<OperationLock>> {
    try_acquire_in(&get_app_data_dir())
}

fn try_acquire_in(dir: &Path) -> AppResult<Option<OperationLock>> {
    let path = dir.join("operation.lock");
    reject_symlink_ancestors(&path)?;
    std::fs::create_dir_all(dir)?;
    let file = OpenOptions::new().create(true).truncate(false).write(true).open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(OperationLock { _file: file })),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_holder_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let first = try_acquire_in(dir.path()).unwrap();
        assert!(first.is_some());
        assert!(try_acquire_in(dir.path()).unwrap().is_none());
        drop(first);
        assert!(try_acquire_in(dir.path()).unwrap().is_some());
    }
}
