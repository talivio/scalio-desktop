//! One running copy per computer. Names and protocol are those of the .NET 0.3.x app
//! (`SingleInstance.cs`), so that old and new never run side by side and each brings the other's
//! window to the front.
use crate::work::lock;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::net::windows::named_pipe::ServerOptions;
use windows::core::HSTRING;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

const GLOBAL: &str = r"Global\Scalio.SingleInstance";
const LOCAL: &str = r"Local\Scalio.SingleInstance";
const PIPE: &str = r"\\.\pipe\Scalio.Activate";
const SIGNAL_TIMEOUT: Duration = Duration::from_secs(2);

/// Held by the first copy. The existence of the mutex counts, not its ownership.
pub struct InstanceLock(Mutex<Option<OwnedHandle>>);

impl InstanceLock {
    /// `None`: another copy is running.
    pub fn acquire() -> Option<Self> {
        Self::acquire_named(GLOBAL, LOCAL)
    }

    fn acquire_named(global: &str, local: &str) -> Option<Self> {
        let held = match create(global) {
            Ok(created) => created,
            // Somebody else's mutex that we may not touch: a copy in another session.
            Err(()) if exists(global) => None,
            // Neither created nor opened. Better two copies than none.
            Err(()) => match create(local) {
                Ok(created) => created,
                Err(()) => return Some(Self(Mutex::new(None))),
            },
        };
        held.map(|handle| Self(Mutex::new(Some(handle))))
    }

    /// The installer and the next version may start from now on.
    pub fn release(&self) {
        lock(&self.0).take();
    }
}

/// `Ok(None)` when it exists already.
fn create(name: &str) -> Result<Option<OwnedHandle>, ()> {
    // SAFETY: the name outlives the call; the last error is read before anything else runs.
    let (handle, error) = unsafe {
        let handle = CreateMutexW(None, false, &HSTRING::from(name));
        (handle, GetLastError())
    };
    let handle = owned(handle.map_err(|_| ())?);
    Ok((error != ERROR_ALREADY_EXISTS).then_some(handle))
}

fn exists(name: &str) -> bool {
    // SAFETY: the name outlives the call.
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(name)) }
        .map(owned)
        .is_ok()
}

fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: a fresh handle that nothing else closes.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

/// Second copy: asks the first one to show itself. Connecting is the whole message.
pub fn signal_running_copy() -> bool {
    signal(PIPE, SIGNAL_TIMEOUT)
}

fn signal(pipe: &str, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        if std::fs::File::options().write(true).open(pipe).is_ok() {
            return true;
        }
        // Not there yet, or serving somebody else.
        if start.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// First copy: calls `activate` for every later start. Runs as long as the app does.
pub async fn listen(activate: impl Fn()) {
    listen_on(PIPE, activate).await;
}

async fn listen_on(pipe: &str, activate: impl Fn()) {
    loop {
        let server = ServerOptions::new()
            .access_outbound(false)
            .max_instances(1)
            .create(pipe);
        match server {
            Ok(server) if server.connect().await.is_ok() => activate(),
            // The last visitor has not hung up yet, or the pipe is refused; never a reason to stop.
            _ => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    /// Never the real names: the installed app may be running on this computer.
    fn name(test: &str) -> String {
        format!("ScalioTest.{test}.{}", std::process::id())
    }

    #[test]
    fn a_second_copy_is_refused_until_the_first_one_releases() {
        let global = format!(r"Local\{}", name("lock"));
        let local = format!(r"Local\{}", name("fallback"));
        let first = InstanceLock::acquire_named(&global, &local).unwrap();
        assert!(InstanceLock::acquire_named(&global, &local).is_none());
        first.release();
        assert!(InstanceLock::acquire_named(&global, &local).is_some());
    }

    #[test]
    fn a_name_that_cannot_be_used_falls_back_to_the_session() {
        let global = format!(r"NoSuchNamespace\{}", name("bad"));
        let local = format!(r"Local\{}", name("session"));
        let first = InstanceLock::acquire_named(&global, &local);
        assert!(first.is_some());
        assert!(InstanceLock::acquire_named(&global, &local).is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn every_signal_activates_the_first_copy() {
        let pipe = format!(r"\\.\pipe\{}", name("pipe"));
        assert!(!signal(&pipe, Duration::ZERO));
        let count = Arc::new(AtomicU32::new(0));
        let (seen, served) = (count.clone(), pipe.clone());
        let server = tokio::spawn(async move {
            listen_on(&served, || {
                seen.fetch_add(1, Ordering::SeqCst);
            })
            .await;
        });
        for expected in 1..=3 {
            let pipe = pipe.clone();
            assert!(
                tokio::task::spawn_blocking(move || signal(&pipe, SIGNAL_TIMEOUT))
                    .await
                    .unwrap()
            );
            for _ in 0..100 {
                if count.load(Ordering::SeqCst) == expected {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert_eq!(count.load(Ordering::SeqCst), expected);
        }
        server.abort();
    }
}
