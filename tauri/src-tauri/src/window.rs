//! The main window: borderless, shown when the page is there, back where it was last time.
use crate::settings::write_json;
use crate::state::App;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use scalio_services::{app::NAME, links};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::window::Color;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const MAIN: &str = "main";
const SIZE: (f64, f64) = (1180.0, 780.0);
const MIN_SIZE: (f64, f64) = (960.0, 640.0);
const SHOW_AT_LATEST: Duration = Duration::from_secs(3);
/// The page background, so that nothing flashes white before the first paint.
const BACKGROUND: Color = Color(10, 10, 10, 255);

/// Physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Placement {
    /// Without maximising.
    bounds: Option<Bounds>,
    #[serde(default)]
    maximized: bool,
}

impl Bounds {
    fn overlap(&self, other: &Self) -> i64 {
        let span = |a: i32, a_len: u32, b: i32, b_len: u32| {
            let end = (i64::from(a) + i64::from(a_len)).min(i64::from(b) + i64::from(b_len));
            (end - i64::from(a.max(b))).max(0)
        };
        span(self.x, self.width, other.x, other.width)
            * span(self.y, self.height, other.y, other.height)
    }

    /// Moved and shrunk until it is completely on the screen it was mostly on. `None` when that
    /// screen is gone.
    fn fit(&self, screens: &[Self]) -> Option<Self> {
        let screen = screens
            .iter()
            .max_by_key(|screen| self.overlap(screen))
            .filter(|screen| self.overlap(screen) > 0)?;
        let place = |at: i32, length: u32, from: i32, room: u32| {
            let length = length.min(room);
            let last = i64::from(from) + i64::from(room - length);
            let at = i64::from(at).clamp(i64::from(from), last);
            (i32::try_from(at).unwrap_or(from), length)
        };
        let (x, width) = place(self.x, self.width, screen.x, screen.width);
        let (y, height) = place(self.y, self.height, screen.y, screen.height);
        Some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

fn file(data_root: &Path) -> PathBuf {
    data_root.join("window.json")
}

fn load(data_root: &Path) -> Placement {
    std::fs::read(file(data_root))
        .ok()
        .and_then(|json| serde_json::from_slice(&json).ok())
        .unwrap_or_default()
}

/// Remembers size and position; a maximised window keeps the bounds from before.
pub fn save_placement(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    let state = app.state::<Arc<App>>();
    let data_root = state.services.paths.data_root();
    if window.is_minimized().unwrap_or(true) {
        return;
    }
    let placement = if window.is_maximized().unwrap_or(false) {
        Placement {
            maximized: true,
            ..load(data_root)
        }
    } else {
        let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size()) else {
            return;
        };
        Placement {
            bounds: Some(Bounds {
                x: at.x,
                y: at.y,
                width: size.width,
                height: size.height,
            }),
            maximized: false,
        }
    };
    if let Err(error) = write_json(&file(data_root), &placement) {
        let log = &state.services.context.log;
        log.warn("window", &format!("Position not saved: {}", error.code()));
    }
}

fn screens(window: &WebviewWindow) -> Vec<Bounds> {
    let monitors = window.available_monitors().unwrap_or_default();
    monitors
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            Bounds {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width,
                height: area.size.height,
            }
        })
        .collect()
}

pub fn open(app: &AppHandle, state: &App) -> tauri::Result<()> {
    let placement = load(state.services.paths.data_root());
    let dev = app
        .config()
        .build
        .dev_url
        .clone()
        .filter(|_| tauri::is_dev());
    let shown = Arc::new(AtomicBool::new(false));
    let show = move |window: &WebviewWindow| {
        if !shown.swap(true, Ordering::SeqCst) {
            // Not earlier: maximising a hidden window shows it.
            if placement.maximized {
                let _ = window.maximize();
            }
            let _ = window.show();
            let _ = window.set_focus();
        }
    };

    let when_loaded = show.clone();
    let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::default())
        .title(NAME)
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
        .center()
        .decorations(cfg!(target_os = "macos"))
        .shadow(true)
        .visible(false)
        .background_color(BACKGROUND)
        .data_directory(state.services.paths.web_view_root())
        .on_navigation(move |url| {
            let stays = is_app_page(url, dev.as_ref());
            if !stays {
                open_outside(url);
            }
            stays
        })
        .on_new_window(|url, _| {
            open_outside(&url);
            NewWindowResponse::Deny
        })
        .on_page_load(move |window, page| {
            if page.event() == PageLoadEvent::Finished {
                when_loaded(&window);
            }
        })
        .build()?;

    if let Some(bounds) = placement.bounds.and_then(|b| b.fit(&screens(&window))) {
        // The position first: moving to a screen with another scale changes the size.
        window.set_position(PhysicalPosition::new(bounds.x, bounds.y))?;
        window.set_size(PhysicalSize::new(bounds.width, bounds.height))?;
    }

    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            crate::exit::ask(&handle);
        }
    });
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SHOW_AT_LATEST).await;
        show(&window);
    });
    Ok(())
}

/// A second start, or the installed 0.3.x app, asked for the window.
pub fn bring_to_front(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn is_app_page(url: &Url, dev: Option<&Url>) -> bool {
    let own = match url.scheme() {
        "http" | "https" => url.host_str() == Some("tauri.localhost"),
        // macOS and Linux.
        "tauri" => url.host_str() == Some("localhost"),
        _ => false,
    };
    own || dev.is_some_and(|dev| dev.origin() == url.origin())
}

/// Same rule as the `open_url` command; everything else goes nowhere.
fn open_outside(url: &Url) {
    if let Ok(url) = links::external_url(url.as_str()) {
        let _ = tauri_plugin_opener::open_url(url, None::<&str>);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn bounds(x: i32, y: i32, width: u32, height: u32) -> Bounds {
        Bounds {
            x,
            y,
            width,
            height,
        }
    }

    const LEFT: Bounds = bounds(-1920, 0, 1920, 1040);
    const MAIN_SCREEN: Bounds = bounds(0, 0, 2560, 1400);

    #[test]
    fn a_window_that_is_on_a_screen_stays_where_it_is() {
        let saved = bounds(-1800, 100, 1180, 780);
        assert_eq!(saved.fit(&[MAIN_SCREEN, LEFT]), Some(saved));
    }

    #[test]
    fn a_window_from_a_missing_screen_is_not_placed() {
        assert_eq!(bounds(-1800, 100, 1180, 780).fit(&[MAIN_SCREEN]), None);
        assert_eq!(bounds(0, 0, 100, 100).fit(&[]), None);
    }

    #[test]
    fn a_window_partly_outside_is_moved_in_and_a_large_one_shrinks() {
        assert_eq!(
            bounds(2000, 1300, 1180, 780).fit(&[MAIN_SCREEN]),
            Some(bounds(1380, 620, 1180, 780))
        );
        assert_eq!(
            bounds(-50, -20, 4000, 3000).fit(&[MAIN_SCREEN]),
            Some(MAIN_SCREEN)
        );
        assert_eq!(
            bounds(i32::MAX - 5, 0, u32::MAX, 10).fit(&[MAIN_SCREEN]),
            None
        );
    }

    #[test]
    fn a_broken_or_missing_file_means_the_default_place() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Placement::default());
        std::fs::write(file(dir.path()), "{ broken").unwrap();
        assert_eq!(load(dir.path()), Placement::default());
        let placement = Placement {
            bounds: Some(MAIN_SCREEN),
            maximized: true,
        };
        write_json(&file(dir.path()), &placement).unwrap();
        assert_eq!(load(dir.path()), placement);
    }

    #[test]
    fn only_the_apps_own_page_may_load() {
        let url = |text: &str| Url::parse(text).unwrap();
        let dev = url("http://localhost:1450");
        assert!(is_app_page(&url("http://tauri.localhost/index.html"), None));
        assert!(is_app_page(&url("tauri://localhost/index.html"), None));
        assert!(is_app_page(&url("http://localhost:1450/x"), Some(&dev)));
        for other in [
            "http://localhost:1450/x",
            "https://talivio.com/",
            "https://tauri.localhost.evil.example/",
            "file:///C:/x.html",
        ] {
            assert!(!is_app_page(&url(other), None), "{other}");
        }
    }
}
