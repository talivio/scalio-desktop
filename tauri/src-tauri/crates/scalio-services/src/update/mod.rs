//! Updates (STANDARD.md section 8): check, download, verify, start the installer.

mod checker;
mod installer;
mod manifest;
mod minisign;
mod preferences;
mod version;

pub use checker::{UpdateChecker, UpdateStatus};
pub use installer::{DownloadedUpdate, UpdateInstaller, INSTALLER_ARGUMENTS};
pub use preferences::UpdatePreferences;
pub use version::compare_versions;

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn normalise_sha256(text: &str) -> Option<String> {
    Some(text.trim().to_ascii_lowercase()).filter(|t| is_sha256(t))
}
