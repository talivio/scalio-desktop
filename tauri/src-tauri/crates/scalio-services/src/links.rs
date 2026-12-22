//! Which addresses the app may open or download from.

use url::Url;

use crate::{Error, Result};

/// The host itself or a dot-separated subdomain; a plain suffix test would also accept `eviltalivio.com`.
fn host_is(url: &Url, domain: &str) -> bool {
    url.host_str()
        .is_some_and(|host| host == domain || host.strip_suffix(domain).is_some_and(|rest| rest.ends_with('.')))
}

/// Links the UI asks to open in the browser. Returns the normalised address.
pub fn external_url(text: &str) -> Result<String> {
    match Url::parse(text) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && host_is(&url, "talivio.com") => Ok(url.into()),
        _ => Err(Error::LinkNotAllowed),
    }
}

/// Where updates may come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpdateHosts {
    Talivio,
    /// Also the local mock server; does not exist in a release build.
    #[cfg(test)]
    TalivioOrLoopback,
}

impl UpdateHosts {
    pub(crate) fn allows(self, url: &Url) -> bool {
        #[cfg(test)]
        if self == Self::TalivioOrLoopback && url.scheme() == "http" && url.host_str() == Some("127.0.0.1") {
            return true;
        }
        url.scheme() == "https" && host_is(url, "talivio.com")
    }

    pub(crate) fn parse(self, text: &str) -> Option<Url> {
        Url::parse(text).ok().filter(|url| self.allows(url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_links_match_the_host_exactly_or_a_subdomain() {
        for ok in ["https://talivio.com/a", "https://scalio.talivio.com/download", "http://talivio.com", "https://TALIVIO.com/"] {
            assert!(external_url(ok).is_ok(), "{ok}");
        }
        for bad in [
            "https://eviltalivio.com/",
            "https://evil-talivio.com/",
            "https://talivio.com.evil.example/",
            "https://talivio.com@evil.example/",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "ms-settings:talivio.com",
            "not a url",
            "",
        ] {
            assert_eq!(external_url(bad), Err(Error::LinkNotAllowed), "{bad}");
        }
    }
}
