//! Who this app is towards Talivio services (STANDARD.md sections 7, 8 and 11).

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue};
use serde::Serialize;

use crate::{Error, Log, Result};

pub const ID: &str = "scalio";
pub const NAME: &str = "Scalio";
pub const PUBLISHER: &str = "Talivio";
pub const BUNDLE_ID: &str = "com.talivio.scalio";
pub const LICENCE: &str = "MIT License. © 2026 Talivio Technology OÜ.";
pub const HEADER_NAME: &str = "X-Talivio-App";

/// Public half of the Talivio update key; the secret half is not on any server.
pub const UPDATE_PUBLIC_KEY: &str = "RWQbjj9tTqoCHUMKOfi0KUj3Cxo556NQB43CxM1DZd+vObmCLyKUoYK0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    Stable,
    Beta,
}

impl Channel {
    /// Anything that is not exactly "beta" is stable: a typo must not put people on test builds.
    pub fn parse(text: &str) -> Self {
        if text.trim().eq_ignore_ascii_case("beta") {
            Self::Beta
        } else {
            Self::Stable
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }
}

/// Version and channel of the running build; the app passes them in.
#[derive(Debug, Clone)]
pub struct AppIdentity {
    version: String,
    channel: Channel,
}

/// Content of the About window.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub id: &'static str,
    pub publisher: &'static str,
    pub version: String,
    pub channel: Channel,
    pub licence: &'static str,
    pub platform: String,
}

impl AppIdentity {
    pub fn new(version: &str, channel: Channel) -> Self {
        let version = version.split('+').next().unwrap_or_default().trim().to_owned();
        Self { version, channel }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn channel(&self) -> Channel {
        self.channel
    }

    /// `windows-x86_64`, as in the header and the manifest file name.
    pub fn platform(&self) -> String {
        format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
    }

    pub fn header_value(&self) -> String {
        format!("{ID}/{} ({})", self.version, self.platform())
    }

    pub fn installer_file_name(&self, version: &str) -> String {
        format!("{NAME}_{version}_{}-setup.exe", std::env::consts::ARCH)
    }

    pub fn info(&self) -> AppInfo {
        AppInfo {
            name: NAME,
            id: BUNDLE_ID,
            publisher: PUBLISHER,
            version: self.version.clone(),
            channel: self.channel,
            licence: LICENCE,
            platform: self.platform(),
        }
    }

    /// Every request carries `X-Talivio-App`.
    pub(crate) fn http(&self, timeout: Duration) -> Result<reqwest::ClientBuilder> {
        let mut headers = HeaderMap::new();
        let value = HeaderValue::from_str(&self.header_value()).map_err(|_| Error::NetworkSetup)?;
        headers.insert(HEADER_NAME, value);
        Ok(reqwest::Client::builder().timeout(timeout).default_headers(headers))
    }

    pub(crate) fn client(&self, timeout: Duration) -> Result<reqwest::Client> {
        self.http(timeout)?.build().map_err(|_| Error::NetworkSetup)
    }
}

/// Public addresses the app reads. Fixed in the build: the environment cannot move them.
#[derive(Debug, Clone)]
pub struct Endpoints {
    /// Product site; `<site>/api/version` is the public version answer from before the manifests existed.
    pub site: String,
    /// Manifests live at `<manifests>/<channel>/latest-<os>-<arch>.json`.
    pub manifests: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self { site: "https://scalio.talivio.com".to_owned(), manifests: "https://talivio.com/desktop/scalio".to_owned() }
    }
}

impl Endpoints {
    pub fn manifest_url(&self, app: &AppIdentity, channel: Channel) -> String {
        format!("{}/{}/latest-{}.json", self.manifests, channel.as_str(), app.platform())
    }
}

/// What every service needs.
#[derive(Clone)]
pub struct Context {
    pub app: AppIdentity,
    pub endpoints: Endpoints,
    pub log: Log,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_follows_the_standard() {
        let app = AppIdentity::new("0.4.0-beta.1+abc123", Channel::Beta);
        assert_eq!(app.version(), "0.4.0-beta.1");
        let info = serde_json::to_value(app.info()).unwrap();
        assert_eq!(info["id"], "com.talivio.scalio");
        assert_eq!(info["publisher"], "Talivio");
        assert_eq!(info["channel"], "beta");
        assert!(LICENCE.contains("Talivio Technology OÜ"));
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            assert_eq!(app.header_value(), "scalio/0.4.0-beta.1 (windows-x86_64)");
            assert_eq!(app.installer_file_name("0.4.0"), "Scalio_0.4.0_x86_64-setup.exe");
            assert_eq!(
                Endpoints::default().manifest_url(&app, Channel::Stable),
                "https://talivio.com/desktop/scalio/stable/latest-windows-x86_64.json"
            );
        }
    }

    #[test]
    fn only_the_word_beta_selects_the_beta_channel() {
        assert_eq!(Channel::parse("beta"), Channel::Beta);
        for other in ["", "stable", "betta", "nightly"] {
            assert_eq!(Channel::parse(other), Channel::Stable);
        }
    }
}
