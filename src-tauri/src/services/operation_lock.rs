//! One change at a time, across the app, the command line tool and a second copy of either.
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

use super::{compatibility::reject_symlink_ancestors, thunderstore_client::get_app_data_dir};
use crate::error::AppResult;

/// Held while files change. macOS releases it when the process ends, even after a crash.
pub struct OperationLock {
    _file: File,
}

/// `None` means that another Macheim process is still changing something after `wait`.
pub fn acquire(wait: Duration) -> AppResult<Option<OperationLock>> {
    acquire_in(&get_app_data_dir(), wait)
}

fn acquire_in(dir: &Path, wait: Duration) -> AppResult<Option<OperationLock>> {
    let give_up = Instant::now() + wait;
    loop {
        let lock = try_acquire_in(dir)?;
        if lock.is_some() || Instant::now() >= give_up {
            return Ok(lock);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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
        assert!(acquire_in(dir.path(), Duration::ZERO).unwrap().is_none());
        // A short change of the other process is waited for.
        let other = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            drop(first);
        });
        assert!(acquire_in(dir.path(), Duration::from_secs(5)).unwrap().is_some());
        other.join().unwrap();
    }
}
