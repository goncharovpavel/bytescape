//! Read Only: scans live only in this session's own temporary folder, nothing of
//! the user's is changed or deleted, and moving files to Trash or AI access is
//! always refused.

mod common;

use std::{
    fs,
    path::Path,
    sync::{Arc, mpsc},
};

use bytescape_core::{
    app::App,
    error::Error,
    model::{Event, ScanStatus, Theme},
    scan::Options,
    settings::Settings,
};
use common::Fixture;

const FILES: &[(&str, usize)] = &[("a/one.txt", 9000), ("a/two.txt", 5000), ("b/three.txt", 7000)];

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn a_scan_from_an_earlier_run_is_not_loaded() {
    let fixture = Fixture::new(FILES);
    let first = fixture.start();
    let meta = first.scan_home();
    assert_eq!(meta.status, ScanStatus::Complete);
    assert_eq!(meta.progress.files_scanned, 3);
    first.app.quit();
    drop(first);
    // A new run starts with no saved scan: nothing is loaded from an earlier session.
    assert_eq!(fixture.start().app.scans(), []);
}

#[test]
fn a_new_scan_replaces_the_one_before() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let first = test.scan_home();
    let second = test.scan_home();
    assert_eq!(test.app.scans(), std::slice::from_ref(&second));
    assert_eq!(names(test.app.session_root()), [second.id]);
    assert!(test.events().contains(&Event::ScanDeleted { scan_id: first.id }));
}

#[test]
fn a_folder_that_cannot_be_scanned_keeps_the_last_scan() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let meta = test.scan_home();
    let start = |folder: &str| test.app.start_scan(folder, Options::default()).unwrap_err();
    assert!(matches!(start("~/nowhere"), Error::FolderNotFound(_)));
    assert!(matches!(start("~/a/one.txt"), Error::NotAFolder(_)));
    assert_eq!(test.app.scans(), [meta]);
}

#[test]
fn scans_live_only_in_this_session_and_are_cleared_on_quit() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let meta = test.scan_home();
    let session = test.app.session_root().to_owned();
    assert!(session.starts_with(fixture.data.path()));
    assert_eq!(names(&session), [meta.id]);
    test.app.quit();
    assert_eq!(test.app.scans(), []);
    assert!(!session.exists(), "this session's own temporary folder is removed");
}

#[test]
fn old_storage_paths_and_keep_settings_are_ignored_and_never_deleted() {
    let fixture = Fixture::new(FILES);
    let victim = fixture.data.path().join("victim");
    let old = fixture.data.path().join("disk-space-visualizer-scans");
    let old_store = old.join("00000000-0000-4000-8000-000000000001");
    fs::create_dir_all(&old_store).unwrap();
    fs::write(old_store.join("lock"), "x").unwrap();
    fs::create_dir(&victim).unwrap();
    fs::write(victim.join("sentinel.txt"), "keep me").unwrap();
    let settings = fixture.setup().settings;
    fs::write(
        &settings,
        serde_json::json!({
            "scanRoot": victim,
            "keepScans": "1d",
            "oldScanRoots": [old],
        })
        .to_string(),
    )
    .unwrap();

    let test = fixture.start();
    assert_eq!(test.app.scans(), []);
    assert!(victim.join("sentinel.txt").exists());
    assert!(old_store.join("lock").exists());
    test.scan_home();
    assert!(victim.join("sentinel.txt").exists());
    assert!(old_store.join("lock").exists());
    test.app.quit();
    assert!(victim.join("sentinel.txt").exists());
    assert!(old_store.join("lock").exists());
    assert_eq!(Settings::load(&settings), Settings::default());
}

#[test]
fn moving_to_trash_and_ai_access_are_always_refused() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let scan = test.scan_home();
    let path = fixture.path("a").display().to_string();

    assert!(matches!(test.app.trash(&scan.id, &[path.clone()]), Err(Error::ReadOnly)));
    assert!(matches!(test.app.ask_to_trash(&scan.id, &[path]), Err(Error::ReadOnly)));
    assert!(!test.app.undo_trash("job"));

    test.app.allow_agents();
    assert_eq!(test.app.agent_key(), None);
    test.app.let_agents_trash(true);
    assert!(!test.app.agents_may_trash());
    test.app.answer_trash("request", true);
    test.app.stop_agents();

    assert!(fixture.path("a").exists());
    assert!(fixture.path("a/one.txt").exists());
    assert_eq!(test.app.scans()[0].progress.files_scanned, 3);
    assert!(test.events().iter().all(|event| !matches!(event, Event::ScanDeleted { .. })));
}

#[cfg(unix)]
#[test]
fn only_this_user_can_read_scan_data() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let meta = test.scan_home();
    let session = test.app.session_root();
    assert_eq!(fs::metadata(session).unwrap().permissions().mode() & 0o777, 0o700);
    let store = test.app.scan(&meta.id).unwrap().store().to_owned();
    assert_eq!(fs::metadata(store).unwrap().permissions().mode() & 0o777, 0o700);
}

#[cfg(unix)]
#[test]
fn a_symlinked_session_base_is_not_used() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new(FILES);
    let real = fixture.data.path().join("real");
    let linked = fixture.data.path().join("linked");
    fs::create_dir(&real).unwrap();
    symlink(&real, &linked).unwrap();
    let mut setup = fixture.setup();
    setup.session_base = linked;
    let test = fixture.start_with(setup);
    assert!(matches!(test.app.start_scan("~", Options::default()), Err(Error::Io(_))));
    assert_eq!(names(&real), Vec::<String>::new());
}

#[test]
fn a_window_can_show_before_the_session_is_open() {
    let fixture = Fixture::new(FILES);
    let app = Arc::new(App::new(fixture.setup(), |_| {}));
    let (send, scans) = mpsc::channel();
    let asked = Arc::clone(&app);
    std::thread::spawn(move || send.send(asked.scans()));
    // Waits for the answer instead of saying that there is none.
    assert!(scans.recv_timeout(std::time::Duration::from_millis(100)).is_err());
    app.open_session();
    assert_eq!(scans.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), []);
}

#[test]
fn the_look_is_known_at_the_next_start() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    assert_eq!(test.app.theme(), None, "as the system looks");
    test.app.set_theme(Theme::Light).unwrap();
    drop(test);
    // Before anything else is: the window needs it first.
    assert_eq!(App::new(fixture.setup(), |_| {}).theme(), Some(Theme::Light));
}
