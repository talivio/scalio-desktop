//! Images in, jobs, results out.
use super::{Opened, Shared};
use crate::error::{AppError, Result};
use crate::work;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use scalio_engine::{collect, compare, probe, thumbnail as small, Collected, Job, JobSpec, Reporter, View, EXTENSIONS};
use scalio_services::Log;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};

/// Sharp on a high-density screen in the largest place that shows one.
const THUMBNAIL: u32 = 480;

#[derive(Debug, Serialize)]
pub struct Shown {
    before: String,
    after: String,
    width: u32,
    height: u32,
}

struct ToLog(Log);

impl Reporter for ToLog {
    fn log(&self, line: &str) {
        self.0.warn("engine", line);
    }
}

fn data_url(jpeg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg))
}

/// Rejects with the reason when images cannot be enlarged on this computer. A good answer is remembered, a bad one is
/// checked again: the user may have installed a driver.
#[tauri::command]
pub async fn engine_status(state: Shared<'_>) -> Result<()> {
    let _permit = state.probing.begin()?;
    // A running job answers the question by itself, and two at once compete for memory.
    if state.engine_works.load(Ordering::Relaxed) || state.queue().is_busy() {
        return Ok(());
    }
    let state = state.inner().clone();
    work::blocking(move || {
        let folder = state.services.paths.cache_root();
        probe(&state.engine, folder, &ToLog(state.services.context.log.clone()))?;
        state.engine_works.store(true, Ordering::Relaxed);
        Ok(())
    })
    .await
}

fn chosen(files: Option<Vec<FilePath>>) -> Collected {
    let paths: Vec<PathBuf> = files.unwrap_or_default().into_iter().filter_map(|file| file.into_path().ok()).collect();
    collect(&paths)
}

/// `kind` is the translated name of the file filter.
#[tauri::command]
pub async fn pick_images(app: AppHandle, window: WebviewWindow, kind: String) -> Result<Collected> {
    work::blocking(move || {
        let dialog = app.dialog().file().set_parent(&window).add_filter(kind, &EXTENSIONS);
        Ok(chosen(dialog.blocking_pick_files()))
    })
    .await
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle, window: WebviewWindow) -> Result<Collected> {
    work::blocking(move || {
        let folder = app.dialog().file().set_parent(&window).blocking_pick_folder();
        Ok(chosen(folder.map(|folder| vec![folder])))
    })
    .await
}

/// Dropped files and folders.
#[tauri::command]
pub async fn inspect(paths: Vec<PathBuf>) -> Result<Collected> {
    work::blocking(move || Ok(collect(&paths))).await
}

#[tauri::command]
pub async fn thumbnail(path: PathBuf) -> Result<String> {
    work::blocking(move || Ok(data_url(&small(&path, THUMBNAIL)?))).await
}

#[tauri::command]
pub async fn jobs(state: Shared<'_>) -> Result<Vec<Job>> {
    Ok(state.queue().jobs())
}

#[tauri::command]
pub async fn add_jobs(state: Shared<'_>, sources: Vec<PathBuf>, spec: JobSpec) -> Result<Vec<Job>> {
    Ok(state.queue().add(sources, spec)?)
}

/// Without an id: everything that is not over.
#[tauri::command]
pub async fn cancel_jobs(state: Shared<'_>, id: Option<u64>) -> Result<()> {
    state.queue().cancel(id);
    Ok(())
}

#[tauri::command]
pub async fn clear_finished(state: Shared<'_>) -> Result<Vec<Job>> {
    state.queue().clear_finished();
    Ok(state.queue().jobs())
}

/// Shows the result in the file manager, or the source while there is none.
#[tauri::command]
pub async fn reveal_job(state: Shared<'_>, id: u64) -> Result<Opened> {
    let job = state.queue().job(id).ok_or_else(AppError::bad_request)?;
    work::blocking(move || {
        let path = job.result.filter(|path| path.exists()).unwrap_or(job.source);
        Ok(Opened { opened: tauri_plugin_opener::reveal_item_in_dir(path).is_ok() })
    })
    .await
}

#[tauri::command]
pub async fn compare_job(state: Shared<'_>, id: u64, view: View) -> Result<Shown> {
    let job = state.queue().job(id).ok_or_else(AppError::bad_request)?;
    work::blocking(move || {
        let result = job.result.ok_or_else(AppError::bad_request)?;
        let both = compare(&job.source, &result, &job.spec, view)?;
        Ok(Shown { before: data_url(&both.before), after: data_url(&both.after), width: both.width, height: both.height })
    })
    .await
}
