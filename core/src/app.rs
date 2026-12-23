//! What the app does, for any UI: runs scans in Read Only mode and keeps their
//! temporary data for this session only. It never changes, moves or deletes the
//! user's files, and AI access is permanently off.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock},
    thread,
    time::{Duration, Instant},
};

use uuid::Uuid;

use crate::{
    dates::OwnReads,
    disk,
    error::{Error, Result},
    model::{Event, ScanMeta, Theme},
    paths::{create_private_dir, display, typed_folder},
    scan::{Options, Scan},
    scanner,
    settings::Settings,
};

/// A big scan needs room for its temporary data, usually on the system drive.
const MIN_FREE_TO_START: u64 = 2 * 1024 * 1024 * 1024;
/// How long quitting waits for a running scan to stop.
const QUIT_WAIT: Duration = Duration::from_secs(3);
/// The private folder this session keeps its own scan data in.
const SESSION_PREFIX: &str = "bytescape-session-";
/// Files a scan store is made of. Only these, and only in our own session folder,
/// are ever removed, one by one. Nothing is removed recursively.
const STORE_FILES: &[&str] = &["entries.bin", "lock", "meta.json", "folders.bin", "errors.json"];

/// Where things are, and what differs in tests.
#[derive(Clone)]
pub struct Setup {
    pub home: PathBuf,
    pub settings: PathBuf,
    /// A real folder under which this session makes one fresh private folder.
    /// In production the system's temporary folder.
    pub session_base: PathBuf,
}

impl Setup {
    /// `None` for a user without a home folder.
    pub fn of_this_user() -> Option<Self> {
        let home = std::env::home_dir().filter(|home| home.is_absolute())?;
        Some(Self {
            settings: home.join(".disk-space-visualizer").join("settings.json"),
            session_base: std::env::temp_dir(),
            home,
        })
    }
}

pub struct App {
    setup: Setup,
    /// Private temporary folder of this session. Nothing in it outlives the app.
    session_root: PathBuf,
    emit: Box<dyn Fn(Event) + Send + Sync>,
    state: Mutex<State>,
    /// Set once the session is ready to answer.
    opened: OnceLock<()>,
    pub own_reads: OwnReads,
}

struct State {
    settings: Settings,
    /// Newest first. Only this session's scans, never read from an earlier run.
    scans: Vec<Arc<Scan>>,
}

impl App {
    /// Quick, so a window can show at once. `open_session` has to follow.
    pub fn new(setup: Setup, emit: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let settings = Settings::load(&setup.settings);
        let session_root = setup.session_base.join(format!("{SESSION_PREFIX}{}", Uuid::new_v4().simple()));
        Self {
            setup,
            session_root,
            emit: Box::new(emit),
            state: Mutex::new(State { settings, scans: Vec::new() }),
            opened: OnceLock::new(),
            own_reads: OwnReads::default(),
        }
    }

    /// Starts a fresh session. Scans of an earlier run are never opened or deleted.
    pub fn open_session(&self) {
        let _ = self.opened.set(());
    }

    pub fn home(&self) -> &Path {
        &self.setup.home
    }

    /// The private temporary folder of this session.
    pub fn session_root(&self) -> &Path {
        &self.session_root
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("nothing panics while holding this")
    }

    // ===== Scans =====

    pub fn scans(&self) -> Vec<ScanMeta> {
        self.opened.wait();
        self.state().scans.iter().map(|scan| scan.meta()).collect()
    }

    pub fn scan(&self, id: &str) -> Result<Arc<Scan>> {
        self.state().scans.iter().find(|scan| scan.id() == id).cloned().ok_or(Error::NoScan)
    }

    /// Starts scanning the folder someone typed, in place of the scans before.
    pub fn start_scan(self: &Arc<Self>, folder: &str, options: Options) -> Result<ScanMeta> {
        self.opened.wait();
        let target = typed_folder(folder, &self.setup.home);
        let metadata = fs::metadata(&target).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Error::FolderNotFound(display(&target)),
            io::ErrorKind::PermissionDenied => Error::NoPermission(display(&target)),
            _ => Error::Io(error),
        })?;
        if !metadata.is_dir() {
            return Err(Error::NotAFolder(display(&target)));
        }
        self.ensure_session_folder()?;
        let root = self.session_root.clone();

        // Checked before anything is deleted, so a refusal keeps the last scan.
        // The space that one takes is about to be free.
        let finished: Vec<_> = self.state().scans.iter().filter(|scan| !scan.is_running()).cloned().collect();
        let last = finished.iter().find(|scan| scan.meta().root_path == display(&target));
        let required_bytes = MIN_FREE_TO_START.max(last.map_or(0, |scan| scan.stored_bytes() / 4 * 5));
        let reclaimed: u64 = finished.iter().map(|scan| scan.stored_bytes()).sum();
        let free_bytes = disk::free_bytes(&root)?;
        if free_bytes + reclaimed < required_bytes {
            return Err(Error::NotEnoughSpace { storage_path: display(&root), free_bytes, required_bytes });
        }
        drop(finished);
        self.delete_scans(|scan| !scan.is_running());

        let scan = Arc::new(Scan::create(&root, target, options)?);
        self.state().scans.insert(0, Arc::clone(&scan));
        let meta = scan.meta();
        let app = Arc::clone(self);
        thread::spawn(move || scanner::run(&scan, options, &app.emit));
        Ok(meta)
    }

    fn delete_scans(&self, unwanted: impl Fn(&Scan) -> bool) {
        let deleted: Vec<_> = self.state().scans.extract_if(.., |scan| unwanted(scan)).collect();
        for scan in deleted {
            let scan_id = scan.id().to_owned();
            self.remove_store(scan);
            (self.emit)(Event::ScanDeleted { scan_id });
        }
    }

    /// Removes only this app's own temporary scan data, one known file at a time.
    fn remove_store(&self, scan: Arc<Scan>) {
        let store = scan.store().to_owned();
        // Closes its files first: some drives cannot delete an open one.
        drop(scan);
        if !self.is_own_store(&store) {
            return;
        }
        remove_own_store(&store);
    }

    /// Only a direct child of this session's private folder, named as a scan id,
    /// and only when neither it nor its parent is a symlink or anything else.
    fn is_own_store(&self, store: &Path) -> bool {
        store.parent() == Some(self.session_root.as_path())
            && store
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| Uuid::try_parse(name).is_ok())
            && is_real_folder(&self.session_root)
            && is_real_folder(store)
    }

    // ===== Read Only =====

    /// AI access is permanently off in Read Only mode.
    pub fn agent_key(&self) -> Option<String> {
        None
    }

    pub fn allow_agents(&self) {}

    pub fn stop_agents(&self) {}

    pub fn agents_may_trash(&self) -> bool {
        false
    }

    pub fn let_agents_trash(&self, _may: bool) {}

    /// Moving files to Trash is disabled permanently, whoever asks.
    pub fn trash(&self, _scan_id: &str, _paths: &[String]) -> Result<()> {
        Err(Error::ReadOnly)
    }

    pub fn undo_trash(&self, _job_id: &str) -> bool {
        false
    }

    /// For an AI app: always refused in Read Only mode.
    pub fn ask_to_trash(&self, _scan_id: &str, _paths: &[String]) -> Result<()> {
        Err(Error::ReadOnly)
    }

    pub fn answer_trash(&self, _id: &str, _yes: bool) {}

    // ===== Settings =====

    /// What the user chose, if anything. Known before the page is, which keeps its own copy.
    pub fn theme(&self) -> Option<Theme> {
        self.state().settings.theme
    }

    pub fn set_theme(&self, theme: Theme) -> Result<()> {
        self.change_settings(|settings| settings.theme = Some(theme))
    }

    fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut state = self.state();
        let mut settings = state.settings.clone();
        change(&mut settings);
        settings.save(&self.setup.settings)?;
        state.settings = settings;
        Ok(())
    }

    // ===== Quitting =====

    /// Stops scans and removes this session's own temporary scan data.
    pub fn quit(&self) {
        let scans = self.state().scans.clone();
        scans.iter().for_each(|scan| scan.stop());
        let started = Instant::now();
        while scans.iter().any(|scan| scan.is_running()) && started.elapsed() < QUIT_WAIT {
            thread::sleep(Duration::from_millis(10));
        }
        drop(scans);
        let all: Vec<_> = self.state().scans.drain(..).collect();
        for scan in all {
            // Never remove data a writer may still hold; it stays in the system temp folder.
            if scan.is_running() {
                continue;
            }
            self.remove_store(scan);
        }
        self.remove_session_folder();
    }

    /// Makes this session's private folder when the first scan needs it.
    fn ensure_session_folder(&self) -> io::Result<()> {
        match fs::symlink_metadata(&self.session_root) {
            Ok(metadata) if metadata.is_dir() => Ok(()),
            Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidInput, "session folder is not a real folder")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                // The base must be a real folder, not a symlink planted in a shared temp folder.
                if !is_real_folder(&self.setup.session_base) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "session base is not a real folder",
                    ));
                }
                create_private_dir(&self.session_root)
            }
            Err(error) => Err(error),
        }
    }

    fn remove_session_folder(&self) {
        if !is_real_folder(&self.session_root) {
            return;
        }
        // Removes it only when empty, and never touches anything inside it.
        let _ = fs::remove_dir(&self.session_root);
    }
}

/// True only for a real folder: a symlink to a folder is not one.
fn is_real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
}

/// Removes known files of one of our own scan stores, then its folder if empty.
/// No recursion, no `remove_dir_all`, no following symlinks.
fn remove_own_store(store: &Path) {
    let remove_file = |path: &Path| match fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => log::error!("{}: {error}", path.display()),
    };
    for name in STORE_FILES {
        remove_file(&store.join(name));
    }
    let _ = fs::remove_dir(store); // stays if anything unexpected is in there
}
