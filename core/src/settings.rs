//! Choices that outlive the app. Only the theme is kept; every path saved by an
//! older version is ignored, so a settings file can never point the app at a
//! folder to change or delete.

use std::{fs, io, path::Path};

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

use crate::{model::Theme, scan::replace_file};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// `None`: as the system looks.
    #[serde(deserialize_with = "or_default")]
    pub theme: Option<Theme>,
}

/// One value that makes no sense should not cost the user the others.
fn or_default<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(input: D) -> Result<T, D::Error> {
    let value = serde_json::Value::deserialize(input)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

impl Settings {
    /// The saved settings, or the defaults where there are none. Unknown fields,
    /// such as the old `scanRoot` and `oldScanRoots`, are dropped on reading.
    pub fn load(path: &Path) -> Self {
        let saved = fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok());
        saved.unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            match fs::symlink_metadata(folder) {
                Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "settings folder is not a real folder",
                    ));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(folder)?,
                Err(error) => return Err(error),
            }
        }
        replace_file(path, &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn come_back_as_saved() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let settings = Settings { theme: Some(Theme::Dark) };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
    }

    #[test]
    fn a_bad_value_does_not_cost_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        fs::write(&path, r#"{"theme": "pink", "new": 1}"#).unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn old_storage_paths_are_never_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        fs::write(
            &path,
            r#"{"scanRoot": "/", "keepScans": "1d", "oldScanRoots": ["/tmp/disk-space-visualizer-scans"], "theme": "dark"}"#,
        )
        .unwrap();
        assert_eq!(Settings::load(&path), Settings { theme: Some(Theme::Dark) });
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_settings_folder_is_not_written_through() {
        use std::os::unix::fs::symlink;
        let folder = tempfile::tempdir().unwrap();
        let real = folder.path().join("real");
        let linked = folder.path().join("linked");
        fs::create_dir(&real).unwrap();
        symlink(&real, &linked).unwrap();
        let path = linked.join("settings.json");
        assert!(Settings { theme: Some(Theme::Dark) }.save(&path).is_err());
        assert!(!real.join("settings.json").exists());
    }
}
