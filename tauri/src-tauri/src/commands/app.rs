use super::{open_in_browser, Opened, Shared};
use crate::error::Result;
use crate::exit;
use serde::Serialize;
use scalio_services::{links, AppInfo};
use tauri::AppHandle;

const MAX_ERROR_CHARS: usize = 2000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    #[serde(flatten)]
    app: AppInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    forced_lang: Option<String>,
    started_after_update: bool,
    app_header: String,
}

#[tauri::command]
pub async fn app_info(state: Shared<'_>) -> Result<Info> {
    let app = &state.services.context.app;
    Ok(Info {
        app: app.info(),
        forced_lang: state.args.lang.clone(),
        started_after_update: state.args.updated,
        app_header: app.header_value(),
    })
}

#[tauri::command]
pub async fn open_url(url: String) -> Result<Opened> {
    open_in_browser(links::external_url(&url)?).await
}

#[tauri::command]
pub async fn client_error(state: Shared<'_>, message: String) -> Result<()> {
    state.services.context.log.error("ui", &scrub(&message));
    Ok(())
}

#[tauri::command]
pub async fn quit(app: AppHandle) -> Result<()> {
    exit::request(&app);
    Ok(())
}

/// The user wants the running jobs to go on.
#[tauri::command]
pub async fn stay_open(state: Shared<'_>) -> Result<()> {
    state.asked_to_close.store(false, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

/// Cuts each line at the first thing that looks like a path: it may hold spaces, so its
/// end cannot be known.
fn scrub(message: &str) -> String {
    let lines: Vec<String> = message
        .lines()
        .map(|line| match path_start(line) {
            Some(at) => format!("{}<path>", &line[..at]),
            None => line.to_owned(),
        })
        .collect();
    lines.join(" | ").chars().take(MAX_ERROR_CHARS).collect()
}

fn path_start(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let slash = |at: usize| matches!(bytes.get(at), Some(b'\\' | b'/'));
    (0..bytes.len()).filter(|&at| line.is_char_boundary(at)).find(|&at| {
        let begins_word = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        let drive = begins_word
            && bytes[at].is_ascii_alphabetic()
            && bytes.get(at + 1) == Some(&b':')
            && slash(at + 2);
        let home = begins_word
            && ["/home/", "/Users/", "/tmp/", "/media/", "/mnt/", "/Volumes/"].iter().any(|root| line[at..].starts_with(root));
        drive || home || bytes[at..].starts_with(br"\\")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_never_reach_the_log_but_script_addresses_do() {
        assert_eq!(
            scrub("Cannot read C:\\Users\\Ada\\My file.txt\nat http://tauri.localhost/a.js:1:2"),
            "Cannot read <path> | at http://tauri.localhost/a.js:1:2"
        );
        assert_eq!(scrub(r"open \\server\share\x"), "open <path>");
        assert_eq!(scrub(r#"{"path":"d:/ışık/x"}"#), r#"{"path":"<path>"#);
        assert_eq!(scrub("open /home/ada/x y.png"), "open <path>");
        assert_eq!(scrub("Hata: ölçü yok"), "Hata: ölçü yok");
        assert_eq!(scrub(&"ş".repeat(9000)).chars().count(), MAX_ERROR_CHARS);
    }
}
