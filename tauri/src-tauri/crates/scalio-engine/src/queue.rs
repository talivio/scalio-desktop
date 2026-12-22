//! Jobs one after another: two at once would only compete for the graphics card.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::{upscale, Cancel, EngineFiles, Error, JobSpec, Reporter, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    Queued,
    Processing,
    Completed,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn is_over(self) -> bool {
        !matches!(self, Self::Queued | Self::Processing)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub source: PathBuf,
    pub spec: JobSpec,
    pub status: JobStatus,
    /// 0–100 while processing.
    pub progress: f32,
    pub error: Option<Error>,
    pub result: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
}

type OnChange = Box<dyn Fn(&Job) + Send + Sync>;
type OnLog = Box<dyn Fn(&str) + Send + Sync>;

struct Entry {
    job: Job,
    cancel: Cancel,
}

#[derive(Default)]
struct State {
    entries: Vec<Entry>,
    last_id: u64,
    closed: bool,
}

struct Shared {
    engine: EngineFiles,
    work: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
    on_change: OnChange,
    on_log: OnLog,
}

/// Dropping the queue does not stop the running job; call [`Queue::close`].
pub struct Queue(Arc<Shared>);

impl Queue {
    /// `work` belongs to the queue: whatever an earlier run left there is removed.
    pub fn new(
        engine: EngineFiles,
        work: &Path,
        on_change: impl Fn(&Job) + Send + Sync + 'static,
        on_log: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        let _ = fs::remove_dir_all(work);
        let shared = Arc::new(Shared {
            engine,
            work: work.to_owned(),
            state: Mutex::default(),
            changed: Condvar::new(),
            on_change: Box::new(on_change),
            on_log: Box::new(on_log),
        });
        let worker = shared.clone();
        std::thread::Builder::new().name("queue".into()).spawn(move || worker.work()).expect("a thread can be started");
        Self(shared)
    }

    pub fn add(&self, sources: Vec<PathBuf>, spec: JobSpec) -> Result<Vec<Job>> {
        spec.check()?;
        let mut state = self.0.lock();
        if state.closed {
            return Err(Error::Cancelled);
        }
        let mut added = Vec::with_capacity(sources.len());
        for source in sources {
            state.last_id += 1;
            let job = Job {
                id: state.last_id,
                name: source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                source,
                spec,
                status: JobStatus::Queued,
                progress: 0.0,
                error: None,
                result: None,
                width: 0,
                height: 0,
            };
            state.entries.push(Entry { job: job.clone(), cancel: Cancel::default() });
            added.push(job);
        }
        drop(state);
        self.0.changed.notify_all();
        Ok(added)
    }

    pub fn jobs(&self) -> Vec<Job> {
        self.0.lock().entries.iter().map(|e| e.job.clone()).collect()
    }

    pub fn job(&self, id: u64) -> Option<Job> {
        self.0.lock().entries.iter().find(|e| e.job.id == id).map(|e| e.job.clone())
    }

    pub fn is_busy(&self) -> bool {
        self.0.lock().entries.iter().any(|e| !e.job.status.is_over())
    }

    /// `None` = every job that is not over.
    pub fn cancel(&self, id: Option<u64>) {
        let mut changed = Vec::new();
        for entry in &mut self.0.lock().entries {
            if entry.job.status.is_over() || id.is_some_and(|id| id != entry.job.id) {
                continue;
            }
            entry.cancel.cancel();
            // The running one ends in the worker, once its process is gone.
            if entry.job.status == JobStatus::Queued {
                entry.job.status = JobStatus::Cancelled;
                changed.push(entry.job.clone());
            }
        }
        changed.iter().for_each(|job| (self.0.on_change)(job));
    }

    /// Takes jobs that are over off the list. Files stay.
    pub fn clear_finished(&self) {
        self.0.lock().entries.retain(|e| !e.job.status.is_over());
    }

    /// Cancels everything, takes no more jobs and waits until the engine process is gone. `false` = still running.
    pub fn close(&self, wait: Duration) -> bool {
        self.0.lock().closed = true;
        self.cancel(None);
        self.0.changed.notify_all();
        let end = Instant::now() + wait;
        while self.is_busy() {
            if Instant::now() >= end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn change(&self, id: u64, edit: impl FnOnce(&mut Job)) {
        let job = {
            let mut state = self.lock();
            let Some(entry) = state.entries.iter_mut().find(|e| e.job.id == id) else { return };
            edit(&mut entry.job);
            entry.job.clone()
        };
        (self.on_change)(&job);
    }

    fn work(&self) {
        loop {
            let (job, cancel) = {
                let mut state = self.lock();
                loop {
                    if state.closed {
                        return;
                    }
                    if let Some(next) = state.entries.iter_mut().find(|e| e.job.status == JobStatus::Queued) {
                        next.job.status = JobStatus::Processing;
                        break (next.job.clone(), next.cancel.clone());
                    }
                    state = self.changed.wait(state).unwrap_or_else(std::sync::PoisonError::into_inner);
                }
            };
            (self.on_change)(&job);
            let reporter = JobReporter { shared: self, id: job.id };
            let folder = self.work.join(job.id.to_string());
            // A panic on one odd image must not end the queue.
            let run = || upscale(&self.engine, &job.source, &job.spec, &folder, &cancel, &reporter);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|_| {
                (self.on_log)("A job ended unexpectedly.");
                let _ = fs::remove_dir_all(&folder);
                Err(Error::EngineFailed)
            });
            if let Err(error) = &result {
                (self.on_log)(&format!("Job {} did not finish: {}", job.id, error.code()));
            }
            self.change(job.id, |job| match result {
                Ok(done) => {
                    (job.status, job.progress) = (JobStatus::Completed, 100.0);
                    (job.width, job.height, job.result) = (done.width, done.height, Some(done.path));
                }
                Err(Error::Cancelled) => job.status = JobStatus::Cancelled,
                Err(error) => (job.status, job.error) = (JobStatus::Failed, Some(error)),
            });
        }
    }
}

struct JobReporter<'a> {
    shared: &'a Shared,
    id: u64,
}

impl Reporter for JobReporter<'_> {
    fn progress(&self, percent: f32) {
        self.shared.change(self.id, |job| job.progress = percent);
    }

    fn log(&self, line: &str) {
        (self.shared.on_log)(line);
    }
}
