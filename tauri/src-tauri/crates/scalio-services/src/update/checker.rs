//! Is there a newer version?

use std::time::Duration;

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use super::manifest::Manifest;
use super::{compare_versions, is_sha256, normalise_sha256, UpdatePreferences};
use crate::links::UpdateHosts;
use crate::{app, Channel, Context, Error, Paths, Result};

/// Only ever produced by [`UpdateChecker`]; not `Deserialize`, so that no value can come from the UI.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current: String,
    pub latest: Option<String>,
    pub update_available: bool,
    /// Below the oldest supported version.
    pub required: bool,
    /// The app may download and install it itself; otherwise it is only announced.
    pub can_install: bool,
    pub download_url: Option<String>,
    pub sha256: Option<String>,
    pub signature: Option<String>,
    pub notes: Option<String>,
    pub channel: Option<Channel>,
    pub size: u64,
    pub skipped: bool,
    /// Nothing could be reached; this is not "up to date".
    pub check_failed: bool,
}

impl UpdateStatus {
    pub(super) fn installable(&self) -> bool {
        // The macOS and Linux packages are replaced by the user or the package manager.
        cfg!(windows)
            && self.update_available
            && self.download_url.is_some()
            && self.sha256.as_deref().is_some_and(is_sha256)
            && self.signature.as_deref().is_some_and(|s| !s.trim().is_empty())
    }

    fn sealed(mut self) -> Self {
        self.can_install = self.installable();
        self
    }
}

/// `/api/version` of the product site, from before the manifests existed.
#[derive(Deserialize)]
struct SiteVersion {
    latest: Option<String>,
    url: Option<String>,
    minimum: Option<String>,
    sha256: Option<String>,
}

pub struct UpdateChecker {
    http: reqwest::Client,
    context: Context,
    preferences: UpdatePreferences,
    public_key: String,
    hosts: UpdateHosts,
}

impl UpdateChecker {
    pub fn new(context: &Context, paths: &Paths) -> Result<Self> {
        Ok(Self {
            http: context.app.client(Duration::from_secs(6))?,
            context: context.clone(),
            preferences: UpdatePreferences::new(context, paths),
            public_key: app::UPDATE_PUBLIC_KEY.to_owned(),
            hosts: UpdateHosts::Talivio,
        })
    }

    /// Never fails; `check_failed` tells that nothing could be reached.
    pub async fn check(&self) -> UpdateStatus {
        // A beta build also reads stable, so that it does not get stuck on an old beta.
        let channels: &[Channel] = match self.context.app.channel() {
            Channel::Beta => &[Channel::Beta, Channel::Stable],
            Channel::Stable => &[Channel::Stable],
        };
        let mut best: Option<Manifest> = None;
        let (mut reached, mut refused) = (false, false);
        for channel in channels {
            match self.manifest(*channel).await {
                Ok(Some(manifest)) => {
                    reached = true;
                    if best.as_ref().is_none_or(|b| compare_versions(&manifest.version, &b.version).is_gt()) {
                        best = Some(manifest);
                    }
                }
                Ok(None) => reached = true,
                Err(Error::UpdateBadManifest { field }) => {
                    (reached, refused) = (true, true);
                    self.context.log.warn("update", &format!("Manifest refused ({}): {field}", channel.as_str()));
                }
                Err(_) => self.context.log.debug("update", &format!("Manifest not readable ({}).", channel.as_str())),
            }
        }
        if let Some(manifest) = best {
            return self.status_of(manifest);
        }
        if refused {
            return self.no_update();
        }
        match self.ask_site().await {
            Some(status) => status,
            None => UpdateStatus { check_failed: !reached, ..self.no_update() },
        }
    }

    fn no_update(&self) -> UpdateStatus {
        UpdateStatus { current: self.context.app.version().to_owned(), ..UpdateStatus::default() }
    }

    /// `Ok(None)` = not published yet.
    async fn manifest(&self, channel: Channel) -> Result<Option<Manifest>> {
        let url = self.context.endpoints.manifest_url(&self.context.app, channel);
        let response = self.http.get(url).send().await.map_err(|_| Error::NetworkUnreachable)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let response = response.error_for_status().map_err(|_| Error::NetworkUnreachable)?;
        let body = response.bytes().await.map_err(|_| Error::NetworkUnreachable)?;
        Manifest::parse(&body, app::ID, self.hosts).map(Some)
    }

    fn status_of(&self, manifest: Manifest) -> UpdateStatus {
        let running = self.context.app.version();
        let newer = compare_versions(&manifest.version, running).is_gt();
        let required = newer && manifest.min_supported.as_deref().is_some_and(|m| compare_versions(m, running).is_gt());
        self.log_result("manifest", &manifest.version, newer, required);
        UpdateStatus {
            current: running.to_owned(),
            update_available: newer,
            required,
            can_install: false,
            skipped: newer && self.preferences.skipped_version().as_deref() == Some(manifest.version.as_str()),
            latest: Some(manifest.version),
            download_url: Some(manifest.url),
            sha256: Some(manifest.sha256),
            // Without a key nothing can be verified, so the update is only announced.
            signature: (!self.public_key.trim().is_empty()).then_some(manifest.signature),
            notes: manifest.notes,
            channel: Some(manifest.channel),
            size: manifest.size,
            check_failed: false,
        }
        .sealed()
    }

    /// Announces only: this answer has no signature.
    async fn ask_site(&self) -> Option<UpdateStatus> {
        let url = format!("{}/api/version", self.context.endpoints.site);
        let response = self.http.get(url).send().await.ok()?.error_for_status().ok()?;
        let answer: SiteVersion = serde_json::from_slice(&response.bytes().await.ok()?).ok()?;
        let latest = answer.latest?;
        let running = self.context.app.version();
        let newer = compare_versions(&latest, running).is_gt();
        let required = answer.minimum.is_some_and(|m| compare_versions(&m, running).is_gt());
        self.log_result("site", &latest, newer, required);
        Some(UpdateStatus {
            latest: Some(latest),
            update_available: newer,
            required,
            download_url: answer.url,
            sha256: answer.sha256.as_deref().and_then(normalise_sha256),
            ..self.no_update()
        })
    }

    fn log_result(&self, source: &str, published: &str, newer: bool, required: bool) {
        let note = match (newer, required) {
            (_, true) => " · required",
            (true, _) => " · newer",
            _ => "",
        };
        let running = self.context.app.version();
        self.context.log.info("update", &format!("Version check ({source}) · running {running} · published {published}{note}"));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::manifest::tests::{parsed, sample};
    use super::*;
    use crate::testkit::{context_with_log, paths, Mock, Reply, Request};
    use crate::Log;

    struct Kit {
        _dir: tempfile::TempDir,
        mock: Mock,
        checker: UpdateChecker,
    }

    fn kit(channel: Channel, mock: Mock) -> Kit {
        let dir = tempfile::tempdir().unwrap();
        let paths = paths(dir.path());
        let context = context_with_log(&mock, Log::new(paths.logs_root()), "2.6.0", channel);
        let checker = UpdateChecker::new(&context, &paths).unwrap();
        Kit { _dir: dir, mock, checker }
    }

    fn stable(respond: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Kit {
        kit(Channel::Stable, Mock::start(respond))
    }

    fn decide(changes: serde_json::Value) -> UpdateStatus {
        kit(Channel::Stable, Mock::closed()).checker.status_of(parsed(changes).unwrap())
    }

    #[test]
    fn a_newer_manifest_offers_an_installable_update() {
        let status = decide(json!({}));
        assert!(status.update_available && !status.required && !status.skipped);
        assert_eq!(status.can_install, cfg!(windows));
        assert_eq!(status.notes.as_deref(), Some("Bug fixes."));
        let shown = serde_json::to_value(&status).unwrap();
        assert!(shown["canInstall"] == cfg!(windows) && shown["downloadUrl"].is_string() && shown["checkFailed"] == false);
    }

    #[test]
    fn below_min_supported_the_update_is_mandatory() {
        assert!(decide(json!({ "min_supported": "2.6.1" })).required);
    }

    #[test]
    fn the_same_or_an_older_version_is_not_offered() {
        assert!(!decide(json!({ "version": "2.6.0" })).update_available);
        let older = decide(json!({ "version": "2.5.9", "min_supported": "2.7.0" }));
        assert!(!older.required && !older.can_install);
    }

    #[test]
    fn without_a_public_key_nothing_is_installed() {
        let mut kit = kit(Channel::Stable, Mock::closed());
        kit.checker.public_key = String::new();
        let status = kit.checker.status_of(parsed(json!({})).unwrap());
        assert!(status.update_available && !status.can_install);
    }

    #[test]
    fn a_skipped_version_is_marked() {
        let kit = kit(Channel::Stable, Mock::closed());
        kit.checker.preferences.skip("2.7.0").unwrap();
        assert!(kit.checker.status_of(parsed(json!({})).unwrap()).skipped);
        assert!(!kit.checker.status_of(parsed(json!({ "version": "2.8.0" })).unwrap()).skipped);
    }

    #[tokio::test]
    async fn a_stable_build_reads_only_the_stable_manifest_with_the_talivio_header() {
        let kit = stable(|_| Reply::json(200, sample(json!({ "version": "99.0.0" }))));
        assert_eq!(kit.checker.check().await.can_install, cfg!(windows));
        let seen = kit.mock.requests();
        assert_eq!(seen.len(), 1);
        let app = &kit.checker.context.app;
        assert_eq!(seen[0].path, format!("/desktop/scalio/stable/latest-{}.json", app.platform()));
        assert_eq!(seen[0].header("x-talivio-app"), Some(app.header_value().as_str()));
    }

    #[tokio::test]
    async fn a_beta_build_reads_beta_and_stable_and_takes_the_higher_version() {
        for (beta, expected) in [("2.7.0-beta.3", "2.7.0"), ("2.8.0-beta.1", "2.8.0-beta.1")] {
            let mock = Mock::start(move |r| {
                let version = if r.path.contains("/beta/") { beta } else { "2.7.0" };
                Reply::json(200, sample(json!({ "version": version })))
            });
            let kit = kit(Channel::Beta, mock);
            assert_eq!(kit.checker.check().await.latest.as_deref(), Some(expected));
            let paths: Vec<_> = kit.mock.requests().into_iter().map(|r| r.path).collect();
            assert!(paths.len() == 2 && paths[0].contains("/beta/") && paths[1].contains("/stable/"));
        }
    }

    #[tokio::test]
    async fn no_network_at_all_is_a_failed_check_not_up_to_date() {
        let status = kit(Channel::Stable, Mock::closed()).checker.check().await;
        assert!(status.check_failed && !status.update_available);
    }

    #[tokio::test]
    async fn a_missing_manifest_falls_back_to_the_site_without_install() {
        let sha = "AB".repeat(32);
        let kit = stable(move |r| {
            if r.path.ends_with(".json") {
                return Reply::json(404, "");
            }
            Reply::json(200, format!(r#"{{"latest":"99.0.0","url":"https://scalio.talivio.com/download","sha256":"{sha}"}}"#))
        });
        let status = kit.checker.check().await;
        assert_eq!(kit.mock.requests()[1].path, "/api/version");
        assert!(status.update_available && !status.can_install && !status.check_failed);
        assert_eq!(status.sha256, Some("ab".repeat(32)));
    }

    #[tokio::test]
    async fn a_malformed_site_checksum_counts_as_none() {
        let kit = stable(|r| {
            if r.path.ends_with(".json") { Reply::json(404, "") } else { Reply::json(200, r#"{"latest":"99.0.0","sha256":"zz"}"#) }
        });
        let status = kit.checker.check().await;
        assert!(status.sha256.is_none() && !status.can_install);
    }

    #[tokio::test]
    async fn another_apps_manifest_is_ignored_entirely() {
        let kit = stable(|_| Reply::json(200, sample(json!({ "app": "salvio", "version": "99.0.0" }))));
        let status = kit.checker.check().await;
        assert!(!status.update_available && status.latest.is_none() && !status.check_failed);
        assert_eq!(kit.mock.requests().len(), 1);
    }
}
