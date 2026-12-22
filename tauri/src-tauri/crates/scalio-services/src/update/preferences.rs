//! `update.json`: the version the user chose to skip.

use std::fs;
use std::path::PathBuf;

use super::version;
use crate::{Context, Error, Log, Paths, Result};

#[derive(Clone)]
pub struct UpdatePreferences {
    file: PathBuf,
    log: Log,
}

impl UpdatePreferences {
    pub fn new(context: &Context, paths: &Paths) -> Self {
        Self { file: paths.update_file(), log: context.log.clone() }
    }

    pub fn skipped_version(&self) -> Option<String> {
        let json = fs::read(&self.file).ok()?;
        match serde_json::from_slice::<serde_json::Value>(&json) {
            Ok(value) => value.get("skipped_version")?.as_str().map(str::to_owned),
            Err(_) => {
                self.log.debug("update", "update.json is not readable.");
                None
            }
        }
    }

    pub fn skip(&self, version: &str) -> Result<()> {
        version::parse(version).ok_or(Error::UpdateBadVersion)?;
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::write(&e))?;
        }
        fs::write(&self.file, serde_json::json!({ "skipped_version": version }).to_string()).map_err(|e| Error::write(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{context, paths, Mock};

    #[test]
    fn a_skipped_version_is_stored_in_user_data_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let preferences = UpdatePreferences::new(&context(&Mock::closed()), &paths(dir.path()));
        assert_eq!(preferences.skipped_version(), None);
        preferences.skip("0.4.0").unwrap();
        assert_eq!(preferences.skipped_version().as_deref(), Some("0.4.0"));
        assert_eq!(fs::read_to_string(&preferences.file).unwrap(), r#"{"skipped_version":"0.4.0"}"#);
        assert_eq!(preferences.skip("not a version"), Err(Error::UpdateBadVersion));
        fs::write(&preferences.file, "{ broken").unwrap();
        assert_eq!(preferences.skipped_version(), None);
    }

    /// Pairs with the C# compatibility check; does nothing without the variable.
    #[test]
    fn csharp_compatibility() {
        let Some(dir) = std::env::var_os("SCALIO_COMPAT_DIR").map(PathBuf::from) else { return };
        let mut preferences = UpdatePreferences::new(&context(&Mock::closed()), &paths(&dir));
        preferences.file = dir.join("update-csharp.json");
        let version = preferences.skipped_version().unwrap();
        assert_eq!(version, "0.4.0-beta.1+x");
        preferences.file = dir.join("update-rust.json");
        preferences.skip(&version).unwrap();
    }
}
