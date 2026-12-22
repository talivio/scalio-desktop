//! Everything the app holds for its whole run, started in the right order.

use crate::{
    AppIdentity, Context, Endpoints, Log, MigrationOutcome, MigrationResult, Paths, Result, Roots, UpdateChecker,
    UpdateInstaller, UpdatePreferences,
};

pub struct Services {
    pub context: Context,
    pub paths: Paths,
    pub migration: MigrationResult,
    pub updates: UpdateChecker,
    pub installer: UpdateInstaller,
    pub update_preferences: UpdatePreferences,
}

impl Services {
    /// Copies the old folder if needed, opens the log, removes old downloads. Call it once, before anything (the
    /// WebView included) creates the new data folder; otherwise the old data would not be copied.
    pub fn start(roots: &Roots, app: AppIdentity, endpoints: Endpoints) -> Result<Self> {
        let (paths, migration) = Paths::prepare(roots);
        let log = Log::new(paths.logs_root());
        log.start("app", app.version());
        match migration.outcome {
            MigrationOutcome::NotNeeded => {}
            MigrationOutcome::Copied => {
                log.info("paths", &format!("Old data folder copied: {} files, {} bytes.", migration.files, migration.bytes));
            }
            MigrationOutcome::Failed => {
                let error = migration.error.as_deref().unwrap_or_default();
                log.warn("paths", &format!("Old data folder could not be copied, still in use: {error}"));
            }
        }
        let context = Context { app, endpoints, log };
        let installer = UpdateInstaller::new(&context, &paths)?;
        installer.cleanup_downloads();
        Ok(Self {
            updates: UpdateChecker::new(&context, &paths)?,
            update_preferences: UpdatePreferences::new(&context, &paths),
            installer,
            migration,
            paths,
            context,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Channel;

    #[test]
    fn starting_copies_old_data_logs_it_and_removes_old_downloads() {
        let dir = tempfile::tempdir().unwrap();
        let roots = Roots::under(dir.path());
        std::fs::create_dir_all(dir.path().join("Local/Scalio")).unwrap();
        std::fs::write(dir.path().join("Local/Scalio/update.json"), r#"{"skipped_version":"0.4.0"}"#).unwrap();
        let updates = dir.path().join("Local/Talivio/Scalio/updates");
        std::fs::create_dir_all(&updates).unwrap();
        std::fs::write(updates.join("Scalio_0.3.0_x86_64-setup.exe"), "x").unwrap();

        let app = AppIdentity::new("0.4.0", Channel::Stable);
        let services = Services::start(&roots, app, Endpoints::default()).unwrap();
        assert_eq!(services.migration.outcome, MigrationOutcome::Copied);
        assert_eq!(services.update_preferences.skipped_version().as_deref(), Some("0.4.0"));
        assert_eq!(std::fs::read_dir(&updates).unwrap().count(), 0);
        assert!(services.context.log.read_all().contains("Old data folder copied: 1 files"));
    }
}
