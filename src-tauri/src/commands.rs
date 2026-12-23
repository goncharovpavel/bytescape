//! What the window can ask for. Each command is one function in `src/api.ts`.
//! `async` keeps them off the thread that draws the window.
//!
//! Read Only: there is no command that moves files to Trash, deletes user data,
//! changes storage settings, or turns on AI access. Those commands are not
//! registered, so IPC cannot reach them either.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use bytescape_core::{
    app::App,
    cleanup::{self, DuplicateSet, Suggestion},
    dates,
    error::Error,
    file_types::{self, FileTypes, Files, Filter},
    hidden::{self, HiddenFolders},
    model::{FileDates, Folder, ScanMeta, StartPlace, Theme},
    open::{self, Action, Plan},
    scan::Options,
    start,
};
use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow, ipc::Invoke};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::window;

type Core<'a> = State<'a, Arc<App>>;
type Result<T> = std::result::Result<T, Failure>;

/// Why something did not work, for the window to show.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    message: String,
}

impl<E: Into<Error>> From<E> for Failure {
    fn from(error: E) -> Self {
        let error = error.into();
        Self { message: error.to_string() }
    }
}

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        start_places,
        scans,
        start_scan,
        stop_scan,
        folder,
        suggestions,
        duplicates,
        hidden_folders,
        needs_access,
        open_privacy_settings,
        file_types,
        files,
        file_dates,
        open_item,
        pick_folder,
        set_theme
    ]
}

// ===== Scans =====

#[tauri::command(async)]
fn start_places(app: Core<'_>) -> Vec<StartPlace> {
    start::places(app.home())
}

#[tauri::command(async)]
fn scans(app: Core<'_>) -> Vec<ScanMeta> {
    app.scans()
}

#[tauri::command(async)]
fn start_scan(app: Core<'_>, folder: String, max_depth: u32, include_hidden: bool) -> Result<ScanMeta> {
    Ok(app.start_scan(&folder, Options { max_depth, include_hidden })?)
}

#[tauri::command(async)]
fn stop_scan(app: Core<'_>, scan_id: String) -> Result<()> {
    app.scan(&scan_id)?.stop();
    Ok(())
}

#[tauri::command(async)]
fn folder(app: Core<'_>, scan_id: String, path: String) -> Result<Folder> {
    Ok(app.scan(&scan_id)?.folder(Path::new(&path))?)
}

#[tauri::command(async)]
fn suggestions(app: Core<'_>, scan_id: String) -> Result<Vec<Suggestion>> {
    Ok(cleanup::suggest(&*app.scan(&scan_id)?, app.home())?)
}

#[tauri::command(async)]
fn duplicates(app: Core<'_>, scan_id: String) -> Result<Vec<DuplicateSet>> {
    Ok(cleanup::duplicates(&*app.scan(&scan_id)?, app.home(), &app.own_reads)?)
}

#[tauri::command(async)]
fn file_types(app: Core<'_>, scan_id: String, filter: Filter) -> Result<FileTypes> {
    const MOST_SHOWN: usize = 240;
    Ok(file_types::file_types(&*app.scan(&scan_id)?, &filter, MOST_SHOWN)?)
}

#[tauri::command(async)]
fn files(app: Core<'_>, scan_id: String, filter: Filter, offset: usize, limit: usize) -> Result<Files> {
    Ok(file_types::largest_files(&*app.scan(&scan_id)?, &filter, offset, limit)?)
}

#[tauri::command(async)]
fn file_dates(app: Core<'_>, scan_id: String, paths: Vec<String>) -> Result<Vec<FileDates>> {
    let scanned = app.scan(&scan_id)?.meta().root_path;
    Ok(dates::file_dates(Path::new(&scanned), &paths, &app.own_reads))
}

// ===== Looking at files =====

#[tauri::command(async)]
fn open_item(handle: AppHandle, path: PathBuf, action: Action) -> Result<()> {
    let opener = handle.opener();
    let opened = match open::plan(&path, action)? {
        Plan::Open(path) => opener.open_path(path.to_string_lossy(), None::<&str>),
        Plan::Select(path) => opener.reveal_item_in_dir(path),
    };
    Ok(opened.map_err(std::io::Error::other)?)
}

#[tauri::command(async)]
fn hidden_folders(app: Core<'_>, scan_id: String) -> Result<Option<HiddenFolders>> {
    Ok(hidden::hidden(&*app.scan(&scan_id)?, app.home()))
}

#[tauri::command(async)]
fn needs_access(app: Core<'_>) -> bool {
    hidden::needs_access(app.home())
}

/// Where the user can let this app read everything. macOS has no question for it that
/// an app could ask.
#[tauri::command(async)]
fn open_privacy_settings(handle: AppHandle) -> Result<()> {
    let page = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
    Ok(handle.opener().open_url(page, None::<&str>).map_err(std::io::Error::other)?)
}

#[tauri::command(async)]
fn pick_folder(window: WebviewWindow, title: String) -> Option<PathBuf> {
    let picked = window.dialog().file().set_parent(&window).set_title(title).blocking_pick_folder();
    picked.and_then(|folder| folder.into_path().ok())
}

// ===== Settings =====

/// The page has changed already; this is for its frame, and for the next start.
#[tauri::command(async)]
fn set_theme(app: Core<'_>, window: WebviewWindow, theme: Theme) -> Result<()> {
    let _ = window.set_theme(Some(window::frame(theme)));
    Ok(app.set_theme(theme)?)
}
