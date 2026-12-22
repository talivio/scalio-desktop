use super::{open_folder, Opened, Shared};
use crate::error::Result;
use crate::settings::write_file;
use crate::work;
use serde::Serialize;
use scalio_engine::Model;
use scalio_services::support::write_bundle;
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

const LOG_TAIL_BYTES: usize = 200 * 1024;

#[derive(Debug, Serialize)]
pub struct Saved {
    saved: bool,
}

#[tauri::command]
pub async fn create_support_bundle(state: Shared<'_>) -> Result<Opened> {
    let state = state.inner().clone();
    work::blocking(move || {
        let services = &state.services;
        let engine = Model::ALL.iter().find_map(|m| state.engine.check(*m).err()).map_or("present", |e| e.code());
        let path = write_bundle(&services.context, &services.paths, &[("Engine", engine.to_owned())])?;
        Ok(Opened {
            opened: tauri_plugin_opener::reveal_item_in_dir(path).is_ok(),
        })
    })
    .await
}

#[tauri::command]
pub async fn open_log_folder(state: Shared<'_>) -> Result<Opened> {
    open_folder(state.services.context.log.directory()).await
}

#[tauri::command]
pub async fn log_tail(state: Shared<'_>) -> Result<String> {
    let log = state.services.context.log.clone();
    work::blocking(move || Ok(tail(&log.read_all(), LOG_TAIL_BYTES).to_owned())).await
}

/// The user picks the place; the page only suggests a name.
#[tauri::command]
pub async fn save_text_file(
    app: AppHandle,
    window: WebviewWindow,
    suggested_name: String,
    text: String,
) -> Result<Saved> {
    work::blocking(move || {
        let chosen = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_file_name(plain_name(&suggested_name))
            .blocking_save_file()
            .and_then(|file| file.into_path().ok());
        if let Some(path) = &chosen {
            write_file(path, text.as_bytes())?;
        }
        Ok(Saved {
            saved: chosen.is_some(),
        })
    })
    .await
}

/// The last whole lines that fit into `limit` bytes.
fn tail(text: &str, limit: usize) -> &str {
    let Some(mut start) = text.len().checked_sub(limit).filter(|start| *start > 0) else {
        return text;
    };
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let rest = &text[start..];
    rest.find('\n').map_or(rest, |at| &rest[at + 1..])
}

/// Without the characters that would make it a path.
fn plain_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tail_holds_whole_lines_and_never_more_than_the_limit() {
        assert_eq!(tail("one\ntwo\n", 100), "one\ntwo\n");
        assert_eq!(tail("one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(tail("şşşşşş", 5), "şş");
        assert_eq!(tail("", 5), "");
    }

    #[test]
    fn a_suggested_name_cannot_point_to_a_folder() {
        assert_eq!(plain_name(r"..\..\x:y.txt"), "....xy.txt");
        assert_eq!(plain_name("scalio-log.txt"), "scalio-log.txt");
    }
}
