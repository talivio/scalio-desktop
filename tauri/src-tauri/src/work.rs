//! Exclusive work: one of a kind at a time.
use crate::error::{AppError, Result};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::OwnedMutexGuard;

pub type Permit = OwnedMutexGuard<()>;

/// One kind of work.
#[derive(Clone, Default)]
pub struct Slot(Arc<tokio::sync::Mutex<()>>);

impl Slot {
    pub fn begin(&self) -> Result<Permit> {
        self.0
            .clone()
            .try_lock_owned()
            .map_err(|_| AppError::busy())
    }
}

/// Lets an event through at most ten times per second.
#[derive(Default)]
pub struct Throttle(Mutex<Option<Instant>>);

impl Throttle {
    const GAP: Duration = Duration::from_millis(100);

    pub fn allows(&self, now: Instant) -> bool {
        let mut last = lock(&self.0);
        let due = last.is_none_or(|last| now.saturating_duration_since(last) >= Self::GAP);
        if due {
            *last = Some(now);
        }
        due
    }
}

pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| Err(AppError::internal()))
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_run_of_the_same_kind_is_busy_until_the_first_one_ends() {
        let slot = Slot::default();
        let permit = slot.begin().unwrap();
        assert_eq!(slot.begin().unwrap_err().code, "busy");
        drop(permit);
        assert!(slot.begin().is_ok());
    }

    #[tokio::test]
    async fn a_panicking_worker_is_an_error_not_the_end() {
        assert_eq!(blocking(|| -> Result<()> { panic!("test") }).await.unwrap_err().code, "internal");
    }

    #[test]
    fn events_are_limited_to_ten_per_second() {
        let throttle = Throttle::default();
        let start = Instant::now();
        let sent = (0..1000)
            .filter(|step| throttle.allows(start + Duration::from_millis(*step)))
            .count();
        assert_eq!(sent, 10);
    }
}
