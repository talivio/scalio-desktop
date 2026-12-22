//! Everything in Scalio that is not image work: data folders, log, support bundle, updates.
//!
//! No Tauri and no translated text.

pub mod app;
pub mod error;
pub mod links;
pub mod log;
pub mod paths;
pub mod support;
pub mod update;

mod services;

#[cfg(test)]
mod testkit;

pub use app::{AppIdentity, AppInfo, Channel, Context, Endpoints};
pub use error::{Error, Result};
pub use log::Log;
pub use paths::{MigrationOutcome, MigrationResult, Paths, Roots};
pub use services::Services;
pub use update::{DownloadedUpdate, UpdateChecker, UpdateInstaller, UpdatePreferences, UpdateStatus};
