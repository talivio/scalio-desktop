//! Leaving without leaving something behind: the engine process ends first, half-made files are removed.
use crate::state::App;
use crate::window::{self, MAIN};
use crate::work;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const WAIT: Duration = Duration::from_secs(8);

/// Close button. With jobs running the page asks first; a second request closes in any case, so that a page that
/// hangs cannot keep the window open.
pub fn ask(app: &AppHandle) {
    let state = app.state::<Arc<App>>();
    if state.queue().is_busy() && !state.asked_to_close.swap(true, Ordering::SeqCst) {
        let _ = app.emit("close-requested", ());
        return;
    }
    request(app);
}

/// Hides the window at once, exits when the engine is gone.
pub fn request(app: &AppHandle) {
    let state = app.state::<Arc<App>>().inner().clone();
    window::save_placement(app);
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.hide();
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = work::blocking(move || Ok(state.queue().close(WAIT))).await;
        app.exit(0);
    });
}
