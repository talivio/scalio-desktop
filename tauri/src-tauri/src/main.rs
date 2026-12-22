//! Scalio desktop app: window, commands and process life. The image work is in `scalio-engine`, data folders and
//! updates are in `scalio-services`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod commands;
mod error;
mod exit;
#[cfg_attr(windows, path = "instance_windows.rs")]
#[cfg_attr(not(windows), path = "instance_unix.rs")]
mod instance;
mod selftest;
mod settings;
mod state;
mod window;
mod work;

use args::{Args, Mode};
use commands::{app, jobs, support, updates};
use instance::InstanceLock;
use state::App;
use std::sync::Arc;
use scalio_services::{AppIdentity, Channel, Endpoints, Log, Roots, Services};
use tauri::{Context, Manager, RunEvent, Wry};

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let context: Context<Wry> = tauri::generate_context!();
    let code = match args.mode {
        Mode::SelfTest => selftest::run(&context),
        Mode::UpdateNow => update_now(&context),
        Mode::Window => match open(args, context) {
            Ok(code) => code,
            Err(reason) => {
                show_error(&reason);
                1
            }
        },
    };
    std::process::exit(code);
}

fn start_services(context: &Context<Wry>) -> Result<Services, String> {
    let version = context.config().version.as_deref().unwrap_or_default();
    let channel = Channel::parse(option_env!("TALIVIO_CHANNEL").unwrap_or_default());
    let roots = Roots::from_system().ok_or("The system did not tell where the user folders are.")?;
    let identity = AppIdentity::new(version, channel);
    let services = Services::start(&roots, identity, Endpoints::default())
        .map_err(|error| format!("Scalio could not start ({}).", error.code()))?;
    log_panics(services.context.log.clone());
    Ok(services)
}

/// 0 = installer started, 2 = nothing newer, 1 = error or Scalio is open: the installer ends a
/// running copy by force, which would interrupt its work, and that copy can update itself.
fn update_now(context: &Context<Wry>) -> i32 {
    let Some(_instance) = InstanceLock::acquire() else {
        return 1;
    };
    match start_services(context) {
        Ok(services) => tauri::async_runtime::block_on(updates::install_now(&services)),
        Err(_) => 1,
    }
}

fn open(args: Args, context: Context<Wry>) -> Result<i32, String> {
    // Before the services: they copy the old data folder and delete old downloads, and a second
    // copy must not do that under the first one.
    let Some(instance) = InstanceLock::acquire() else {
        instance::signal_running_copy();
        return Ok(0);
    };
    let services = start_services(&context)?;
    let log = services.context.log.clone();
    if tauri::webview_version().is_err() {
        log.error("app", "No web view is installed.");
        #[cfg(windows)]
        return Err(
            "Scalio needs the Microsoft Edge WebView2 Runtime. Install it from \
            https://developer.microsoft.com/microsoft-edge/webview2/ and start Scalio again."
                .into(),
        );
        #[cfg(not(windows))]
        return Err("Scalio needs WebKitGTK 4.1 (libwebkit2gtk-4.1-0).".into());
    }
    let state = Arc::new(App::new(args, instance, services));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_http::init())
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            app::app_info,
            app::client_error,
            app::open_url,
            app::quit,
            app::stay_open,
            jobs::engine_status,
            jobs::pick_images,
            jobs::pick_folder,
            jobs::inspect,
            jobs::thumbnail,
            jobs::jobs,
            jobs::add_jobs,
            jobs::cancel_jobs,
            jobs::clear_finished,
            jobs::reveal_job,
            jobs::compare_job,
            updates::check_update,
            updates::update_download,
            updates::update_install,
            updates::update_skip,
            updates::update_settings_get,
            updates::update_settings_set,
            support::create_support_bundle,
            support::open_log_folder,
            support::log_tail,
            support::save_text_file,
        ])
        .setup(move |app| {
            state.start_queue(app.handle());
            window::open(app.handle(), &state)?;
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(instance::listen(move || window::bring_to_front(&handle)));
            Ok(())
        })
        .build(context)
        .map_err(|error| {
            log.error("app", "The window could not be created.");
            format!("The window could not be created: {error}")
        })?;
    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            let state = handle.state::<Arc<App>>();
            state.services.context.log.info("app", "Closing.");
        }
    });
    Ok(0)
}

/// Only where it happened: the message of a panic can hold a file name.
fn log_panics(log: Log) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let place = panic.location().map(ToString::to_string);
        log.error("crash", &format!("Panic at {}", place.unwrap_or_default()));
        before(panic);
    }));
}

#[cfg(not(windows))]
fn show_error(text: &str) {
    eprintln!("{text}");
}

#[cfg(windows)]
fn show_error(text: &str) {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    // SAFETY: both texts outlive the call.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("Scalio"),
            MB_OK | MB_ICONERROR,
        )
    };
}
