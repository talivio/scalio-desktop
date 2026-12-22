//! The bridge: every command the page can call. All are async, because Tauri runs a
//! plain command on the window's thread.
pub mod app;
pub mod jobs;
pub mod support;
pub mod updates;

use crate::error::Result;
use crate::state::App;
use crate::work;
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;

type Shared<'a> = tauri::State<'a, Arc<App>>;

#[derive(Debug, Serialize)]
pub struct Opened {
    opened: bool,
}

/// `url` has to be checked by the caller.
async fn open_in_browser(url: String) -> Result<Opened> {
    work::blocking(move || {
        Ok(Opened {
            opened: tauri_plugin_opener::open_url(url, None::<&str>).is_ok(),
        })
    })
    .await
}

/// The app's own folders only; missing ones are created, so that Explorer has something to show.
async fn open_folder(folder: &Path) -> Result<Opened> {
    let folder = folder.to_path_buf();
    work::blocking(move || {
        let ready = std::fs::create_dir_all(&folder).is_ok();
        Ok(Opened {
            opened: ready && tauri_plugin_opener::open_path(&folder, None::<&str>).is_ok(),
        })
    })
    .await
}
