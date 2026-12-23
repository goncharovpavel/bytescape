//! What the UI and agents receive. Field names match `src/types.ts`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScanStatus {
    Running,
    Complete,
    Cancelled,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    File,
    Directory,
    Symlink,
    Other,
    Inaccessible,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub entries_scanned: u64,
    pub dirs_scanned: u64,
    pub files_scanned: u64,
    pub bytes_scanned: u64,
    pub errors: u64,
}

/// A scan without its contents. Times are milliseconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanMeta {
    pub id: String,
    pub status: ScanStatus,
    pub root_path: String,
    pub started_at: u64,
    pub finished_at: Option<u64>,
    pub max_depth: u32,
    pub include_hidden: bool,
    pub error: Option<String>,
    /// The scan stopped because the drive holding temporary scan data ran low on space.
    #[serde(default)]
    pub out_of_space: bool,
    pub progress: ScanProgress,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanNode {
    pub path: String,
    pub name: String,
    pub kind: NodeKind,
    /// Space on disk; for a folder, of everything in it.
    pub size: u64,
    pub total_children: u64,
    pub error_count: u64,
    /// The system does not let anyone look inside: it has no size.
    pub is_hidden: bool,
    /// How many of those are inside, at any depth.
    pub hidden_count: u32,
    pub modified_at: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanError {
    pub path: String,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Folder {
    pub scan: ScanMeta,
    pub node: ScanNode,
    /// Largest first.
    pub children: Vec<ScanNode>,
    pub errors: Vec<ScanError>,
}

/// `None` when the system does not know, or for a folder's last read.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDates {
    pub path: String,
    pub created_at: Option<f64>,
    pub last_read_at: Option<f64>,
}

/// Where a first scan could start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartPlace {
    pub kind: PlaceKind,
    pub path: String,
    /// "Home folder", or the letter of a disk: "C:".
    pub name: String,
    /// What the user called the disk. Empty for the home folder.
    pub label: String,
    /// Of the disk it is on.
    pub free_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaceKind {
    Home,
    Disk,
}

/// How the window looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LogLevel {
    Info,
    Scan,
    Warn,
    Error,
    Success,
}

/// Pushed to the UI as things happen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Event {
    ScanUpdate { scan: ScanMeta },
    ScanDeleted { scan_id: String },
    Log { scan_id: String, at: u64, level: LogLevel, message: String },
}
