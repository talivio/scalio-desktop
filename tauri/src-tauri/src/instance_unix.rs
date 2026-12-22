//! One running copy per user on macOS and Linux: a locked file, and a socket that brings the first copy to the front.
use crate::work::lock;
use scalio_services::Roots;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tokio::net::UnixListener;

/// Held by the first copy; the system gives it back when the process ends, however it ends.
pub struct InstanceLock(Mutex<Option<File>>);

fn folder() -> Option<PathBuf> {
    let folder = Roots::from_system()?.cache;
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

impl InstanceLock {
    /// `None`: another copy is running.
    pub fn acquire() -> Option<Self> {
        match folder() {
            Some(folder) => Self::acquire_in(&folder),
            // Better two copies than none.
            None => Some(Self(Mutex::new(None))),
        }
    }

    fn acquire_in(folder: &Path) -> Option<Self> {
        let Ok(file) = File::options().create(true).truncate(false).write(true).open(folder.join("instance.lock")) else {
            return Some(Self(Mutex::new(None)));
        };
        match file.try_lock() {
            Err(TryLockError::WouldBlock) => None,
            _ => Some(Self(Mutex::new(Some(file)))),
        }
    }

    pub fn release(&self) {
        lock(&self.0).take();
    }
}

/// Second copy: asks the first one to show itself. Connecting is the whole message.
pub fn signal_running_copy() -> bool {
    folder().is_some_and(|folder| std::os::unix::net::UnixStream::connect(folder.join("activate.sock")).is_ok())
}

/// First copy: calls `activate` for every later start. Runs as long as the app does.
pub async fn listen(activate: impl Fn()) {
    let Some(folder) = folder() else { return };
    let socket = folder.join("activate.sock");
    // Left behind by an earlier run; we hold the lock, so nobody uses it.
    let _ = std::fs::remove_file(&socket);
    let Ok(listener) = UnixListener::bind(&socket) else { return };
    loop {
        match listener.accept().await {
            Ok(_) => activate(),
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_copy_is_refused_until_the_first_one_releases() {
        let dir = tempfile::tempdir().unwrap();
        let first = InstanceLock::acquire_in(dir.path()).unwrap();
        assert!(InstanceLock::acquire_in(dir.path()).is_none());
        first.release();
        assert!(InstanceLock::acquire_in(dir.path()).is_some());
    }
}
