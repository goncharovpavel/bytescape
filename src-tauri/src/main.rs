//! The desktop app: a window around `bytescape-core`. Read Only: it never starts
//! an AI server, and no command moves files to Trash.

// No console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
#[cfg(windows)]
mod splash;
mod tray;
mod window;

use std::sync::Arc;

use bytescape_core::app::{App, Setup};
use log::LevelFilter;
use tauri::{Emitter, Manager, RunEvent, Wry, plugin::TauriPlugin};
use tauri_plugin_log::{Target, TargetKind};

/// The event the window listens to; see `Event` in the core for what it carries.
const EVENT: &str = "bytescape";

fn main() {
    let Some(setup) = Setup::of_this_user() else {
        eprintln!("Bytescape needs a home folder");
        std::process::exit(1);
    };
    run(setup);
}

fn run(setup: Setup) {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| window::show(handle)))
        .plugin(log_file())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(commands::all())
        .setup(move |tauri| {
            let print = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |panic| {
                log::error!("{panic}");
                print(panic);
            }));
            let handle = tauri.handle().clone();
            // Fails only when there is no window left to hear it.
            let app = Arc::new(App::new(setup, move |event| {
                drop(handle.emit(EVENT, event));
            }));
            tauri.manage(Arc::clone(&app));
            app.open_session();
            window::open(tauri.handle(), app.theme())?;
            tray::install(tauri.handle())?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the window could not be created")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                handle.state::<Arc<App>>().quit();
            }
        });
}

/// Warnings only, to stderr. Read Only writes no log file of its own.
fn log_file() -> TauriPlugin<Wry> {
    tauri_plugin_log::Builder::new()
        .level(LevelFilter::Warn)
        .targets([Target::new(TargetKind::Stderr)])
        .build()
}
