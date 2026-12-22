use super::Shared;
use crate::error::{AppError, Result};
use crate::work::{lock, Throttle};
use crate::{exit, window};
use serde::Serialize;
use std::time::Instant;
use scalio_services::{Error, Services, UpdateStatus};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Serialize)]
pub struct Downloaded {
    version: String,
    size: u64,
}

#[derive(Debug, Serialize)]
pub struct UpdateSettings {
    auto: bool,
}

#[derive(Clone, Serialize)]
struct UpdateProgress {
    done: u64,
    total: Option<u64>,
}

#[tauri::command]
pub async fn check_update(state: Shared<'_>) -> Result<UpdateStatus> {
    Ok(state.services.updates.check().await)
}

/// Asks the server again: what the UI saw may be a day old, and its word is not trusted anyway.
#[tauri::command]
pub async fn update_download(app: AppHandle, state: Shared<'_>) -> Result<Downloaded> {
    let _permit = state.updating.begin()?;
    let status = state.services.updates.check().await;
    if status.check_failed {
        return Err(Error::NetworkUnreachable.into());
    }
    if !status.can_install {
        return Err(Error::UpdateNoDownload.into());
    }
    let throttle = Throttle::default();
    let progress = move |done, total| {
        if throttle.allows(Instant::now()) {
            let _ = app.emit("update-progress", UpdateProgress { done, total });
        }
    };
    let update = state.services.installer.download(&status, progress).await?;
    let size = update.size;
    *lock(&state.downloaded) = Some(update);
    Ok(Downloaded {
        version: status.latest.unwrap_or_default(),
        size,
    })
}

/// The installer replaces the running program, so it starts only when no job is running.
#[tauri::command]
pub async fn update_install(app: AppHandle, state: Shared<'_>) -> Result<()> {
    let _permit = state.updating.begin()?;
    let update = lock(&state.downloaded)
        .clone()
        .ok_or(Error::UpdateNoDownload)?;
    if state.queue().is_busy() {
        return Err(AppError::busy());
    }
    state.services.installer.start_installer(&update).await?;
    window::save_placement(&app);
    state.instance.release();
    exit::request(&app);
    Ok(())
}

#[tauri::command]
pub async fn update_skip(state: Shared<'_>, version: String) -> Result<()> {
    Ok(state.services.update_preferences.skip(&version)?)
}

#[tauri::command]
pub async fn update_settings_get(state: Shared<'_>) -> Result<UpdateSettings> {
    Ok(UpdateSettings {
        auto: state.settings.auto_update(),
    })
}

#[tauri::command]
pub async fn update_settings_set(state: Shared<'_>, auto: bool) -> Result<UpdateSettings> {
    state.settings.set_auto_update(auto)?;
    Ok(UpdateSettings { auto })
}

/// `--update-now`; the result is the exit code.
pub async fn install_now(services: &Services) -> i32 {
    let log = &services.context.log;
    let status = services.updates.check().await;
    if status.check_failed {
        log.warn("update", "--update-now: no server could be reached.");
        return 1;
    }
    if !status.can_install {
        log.info("update", "--update-now: nothing to install.");
        return 2;
    }
    let result = match services.installer.download(&status, |_, _| {}).await {
        Ok(update) => services.installer.start_installer(&update).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            log.warn("update", &format!("--update-now failed: {}", error.code()));
            1
        }
    }
}
