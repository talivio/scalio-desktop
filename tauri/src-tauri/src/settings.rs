//! `settings.json` in the data folder. Not in `update.json`: that file is rewritten as a whole when
//! a version is skipped, by this app and by 0.3.x.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use scalio_services::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Check for updates automatically.
    #[serde(default = "yes")]
    auto_update: bool,
}

fn yes() -> bool {
    true
}

pub struct SettingsFile(PathBuf);

impl SettingsFile {
    pub fn new(data_root: &Path) -> Self {
        Self(data_root.join("settings.json"))
    }

    pub fn auto_update(&self) -> bool {
        let read = || serde_json::from_slice::<Settings>(&std::fs::read(&self.0).ok()?).ok();
        read().is_none_or(|settings| settings.auto_update)
    }

    pub fn set_auto_update(&self, auto_update: bool) -> Result<()> {
        write_json(&self.0, &Settings { auto_update })
    }
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let text = serde_json::to_vec(value).unwrap_or_default();
    write_file(path, &text)
}

pub fn write_file(path: &Path, content: &[u8]) -> Result<()> {
    let folder = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    folder
        .and_then(|()| std::fs::write(path, content))
        .map_err(|error| Error::StorageWriteFailed {
            kind: error.kind().to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_updates_are_on_until_switched_off() {
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsFile::new(&dir.path().join("new folder"));
        assert!(settings.auto_update());
        settings.set_auto_update(false).unwrap();
        assert!(!settings.auto_update());
        std::fs::write(&settings.0, "{ broken").unwrap();
        assert!(settings.auto_update());
    }

    #[test]
    fn a_failed_write_is_reported_without_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let error = write_file(dir.path(), b"x").unwrap_err();
        assert_eq!(error.code(), "storage.write_failed");
        assert!(!error.to_string().contains(dir.path().to_str().unwrap()));
    }
}
