//! `--selftest`: checks the usual reasons for an empty window without opening one. Writes nothing.
use scalio_engine::{probe, EngineFiles, Model};
use tauri::{Context, Wry};

type Check = Result<String, String>;

/// Exit code: 0 when every check passed.
pub fn run(context: &Context<Wry>) -> i32 {
    attach_console();
    println!(
        "Scalio {} self-test",
        context.config().version.as_deref().unwrap_or("?")
    );
    let checks = [
        ("Interface files", interface(context)),
        ("Web view", web_view()),
        ("Engine", engine()),
    ];
    for (name, result) in &checks {
        match result {
            Ok(text) => println!("{name:<20} ok      {text}"),
            Err(text) => println!("{name:<20} FAILED  {text}"),
        }
    }
    i32::from(checks.iter().any(|(_, result)| result.is_err()))
}

fn interface(context: &Context<Wry>) -> Check {
    if tauri::is_dev() {
        return Ok("development build, served by Vite".into());
    }
    let read = |name: &str| context.assets().get(&name.into());
    let page = read("index.html").ok_or("missing: index.html")?;
    let files = references(&String::from_utf8_lossy(&page));
    let missing: Vec<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|name| read(name).is_none())
        .collect();
    if missing.is_empty() {
        Ok(format!("embedded, {} files", files.len() + 1))
    } else {
        Err(format!("missing: {}", missing.join(", ")))
    }
}

/// Program and models; with `SCALIO_SELFTEST_GPU` also one tiny image through the graphics card.
fn engine() -> Check {
    let engine = EngineFiles::from_system();
    for model in Model::ALL {
        engine.check(model).map_err(|error| error.to_string())?;
    }
    if std::env::var_os("SCALIO_SELFTEST_GPU").is_none() {
        return Ok("program and models present".into());
    }
    let folder = std::env::temp_dir().join(format!("scalio-selftest-{}", std::process::id()));
    let result = probe(&engine, &folder, &());
    let _ = std::fs::remove_dir_all(&folder);
    result.map(|()| "works on this computer".into()).map_err(|error| error.to_string())
}

fn web_view() -> Check {
    tauri::webview_version().map_err(|_| "not installed".into())
}

/// The local files a page loads. Read from the page itself, so that a new one is never forgotten.
fn references(html: &str) -> Vec<String> {
    let mut found: Vec<String> = [" src=\"", " href=\""]
        .iter()
        .flat_map(|attribute| html.split(attribute).skip(1))
        .filter_map(|rest| rest.split('"').next())
        .filter(|value| !value.is_empty() && !value.contains(':') && !value.starts_with(['#', '?']))
        .map(|value| {
            let path = value.split(['?', '#']).next().unwrap_or(value);
            path.trim_start_matches("./")
                .trim_start_matches('/')
                .to_owned()
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// A window program has no console of its own; without the caller's one the output would be lost.
fn attach_console() {
    #[cfg(windows)]
    attach_to_parent();
}

#[cfg(windows)]
fn attach_to_parent() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: no memory is passed. It fails when there is a console already, or none to attach to.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_a_page_are_read_from_the_page() {
        let html = r##"<link rel="stylesheet" href="/assets/index-1.css"><script type="module"
            src="./assets/index-2.js"></script><img src="data:image/png;base64,xx"><a href="https://talivio.com">
            </a><a href="#top"></a><link href="/assets/index-1.css?v=2">"##;
        assert_eq!(
            references(html),
            ["assets/index-1.css", "assets/index-2.js"]
        );
        assert!(references("<p>placeholder</p>").is_empty());
    }
}
