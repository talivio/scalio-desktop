//! `latest-<os>-<arch>.json`. Anything that could install the wrong thing makes the whole manifest invalid.

use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::{normalise_sha256, version};
use crate::links::UpdateHosts;
use crate::{Channel, Error, Result};

#[derive(Debug, Clone)]
pub(super) struct Manifest {
    pub channel: Channel,
    pub version: String,
    pub notes: Option<String>,
    pub min_supported: Option<String>,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub signature: String,
}

#[derive(Deserialize)]
struct Raw {
    app: Option<String>,
    channel: Option<String>,
    version: Option<String>,
    notes: Option<String>,
    /// Not used, but a manifest with a broken date is refused as in 0.3.x.
    #[serde(rename = "pub_date")]
    _pub_date: Option<DateTime<Utc>>,
    min_supported: Option<String>,
    url: Option<String>,
    #[serde(default)]
    size: i64,
    sha256: Option<String>,
    signature: Option<String>,
}

impl Manifest {
    pub fn parse(json: &[u8], app: &str, hosts: UpdateHosts) -> Result<Self> {
        let bad = |field| Error::UpdateBadManifest { field };
        let raw: Raw = serde_json::from_slice(json).map_err(|_| bad("json"))?;
        // Another app's manifest must never be installed over this one.
        if !raw.app.is_some_and(|a| a.trim().eq_ignore_ascii_case(app)) {
            return Err(bad("app"));
        }
        let read_version = |text: &str| version::parse(text).map(|v| v.to_string());
        let min_supported = match raw.min_supported.filter(|m| !m.trim().is_empty()) {
            Some(text) => Some(read_version(&text).ok_or(bad("min_supported"))?),
            None => None,
        };
        Ok(Self {
            channel: Channel::parse(raw.channel.as_deref().unwrap_or_default()),
            version: raw.version.as_deref().and_then(read_version).ok_or(bad("version"))?,
            notes: raw.notes,
            min_supported,
            url: raw.url.as_deref().and_then(|u| hosts.parse(u)).ok_or(bad("url"))?.into(),
            size: u64::try_from(raw.size).ok().filter(|s| *s > 0).ok_or(bad("size"))?,
            sha256: raw.sha256.as_deref().and_then(normalise_sha256).ok_or(bad("sha256"))?,
            signature: raw.signature.filter(|s| !s.trim().is_empty()).ok_or(bad("signature"))?,
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::{json, Value};

    pub fn sample(changes: Value) -> String {
        let mut manifest = json!({
            "app": "scalio",
            "channel": "stable",
            "version": "2.7.0",
            "notes": "Bug fixes.",
            "notes_i18n": { "tr": "Hata düzeltmeleri." },
            "pub_date": "2026-12-06T10:00:00Z",
            "min_supported": "2.0.0",
            "url": "https://talivio.com/desktop/scalio/stable/Scalio_2.7.0_x86_64-setup.exe",
            "size": 1234,
            "sha256": "ab".repeat(32),
            "signature": "sig",
        });
        for (key, value) in changes.as_object().unwrap() {
            manifest[key] = value.clone();
        }
        manifest.to_string()
    }

    pub fn parsed(changes: Value) -> Result<Manifest> {
        Manifest::parse(sample(changes).as_bytes(), "scalio", UpdateHosts::Talivio)
    }

    #[test]
    fn a_complete_manifest_parses() {
        let m = parsed(json!({ "sha256": "A".repeat(64) })).unwrap();
        assert_eq!((m.channel, m.version.as_str(), m.size), (Channel::Stable, "2.7.0", 1234));
        assert_eq!((m.min_supported.as_deref(), m.notes.as_deref()), (Some("2.0.0"), Some("Bug fixes.")));
        assert_eq!(m.sha256, "a".repeat(64));
        assert_eq!(parsed(json!({ "min_supported": null })).unwrap().min_supported, None);
    }

    #[test]
    fn a_manifest_that_could_install_the_wrong_thing_is_refused() {
        for (field, value) in [
            ("app", json!("salvio")),
            ("app", json!(null)),
            ("version", json!("latest")),
            ("min_supported", json!("two")),
            ("url", json!("http://talivio.com/x.exe")),
            ("url", json!("https://talivio.com.evil.example/x.exe")),
            ("url", json!("https://eviltalivio.com/x.exe")),
            ("sha256", json!("zz")),
            ("signature", json!(null)),
            ("signature", json!(" ")),
            ("size", json!(0)),
            ("size", json!(-5)),
        ] {
            assert_eq!(parsed(json!({ field: value })).unwrap_err(), Error::UpdateBadManifest { field });
        }
        let error = Manifest::parse(b"{not json", "scalio", UpdateHosts::Talivio).unwrap_err();
        assert_eq!(error, Error::UpdateBadManifest { field: "json" });
    }
}
