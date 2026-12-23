use std::io;

use thiserror::Error;

/// Everything that can go wrong, worded for the person using the app.
#[derive(Debug, Error)]
pub enum Error {
    #[error("Scan not found")]
    NoScan,
    #[error("Folder not found: {0}")]
    FolderNotFound(String),
    #[error("No permission to open {0}")]
    NoPermission(String),
    #[error("Not a folder: {0}")]
    NotAFolder(String),
    #[error("Wait for the running scan to finish, or stop it first")]
    ScanRunning,
    #[error("Bytescape is in Read Only mode. Files cannot be moved to Trash, and AI access is turned off.")]
    ReadOnly,
    /// Starting a scan would fill the drive that holds temporary scan data.
    #[error("Not enough free space for temporary scan data in {storage_path}")]
    NotEnoughSpace { storage_path: String, free_bytes: u64, required_bytes: u64 },
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
