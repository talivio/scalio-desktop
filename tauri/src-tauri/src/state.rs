//! Everything the commands share.
use crate::args::Args;
use crate::instance::InstanceLock;
use crate::settings::SettingsFile;
use crate::work::Slot;
use scalio_engine::{EngineFiles, Queue};
use scalio_services::{DownloadedUpdate, Services};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

pub struct App {
    pub args: Args,
    pub instance: InstanceLock,
    pub settings: SettingsFile,
    pub services: Services,
    pub engine: EngineFiles,
    /// The answer of the engine check, once it was good.
    pub engine_works: AtomicBool,
    pub probing: Slot,
    pub updating: Slot,
    pub downloaded: Mutex<Option<DownloadedUpdate>>,
    /// The page was asked whether running jobs may be stopped.
    pub asked_to_close: AtomicBool,
    queue: OnceLock<Queue>,
}

impl App {
    pub fn new(args: Args, instance: InstanceLock, services: Services) -> Self {
        Self {
            args,
            instance,
            settings: SettingsFile::new(services.paths.data_root()),
            services,
            engine: EngineFiles::from_system(),
            engine_works: AtomicBool::new(false),
            probing: Slot::default(),
            updating: Slot::default(),
            downloaded: Mutex::default(),
            asked_to_close: AtomicBool::new(false),
            queue: OnceLock::new(),
        }
    }

    /// Every change of a job goes to the page as `job-changed`.
    pub fn start_queue(&self, app: &AppHandle) {
        let (app, log) = (app.clone(), self.services.context.log.clone());
        self.queue.get_or_init(|| {
            Queue::new(
                self.engine.clone(),
                &self.services.paths.cache_root().join("jobs"),
                move |job| {
                    let _ = app.emit("job-changed", job);
                },
                move |line| log.info("engine", line),
            )
        });
    }

    pub fn queue(&self) -> &Queue {
        self.queue.get().expect("the queue starts before the window")
    }
}
