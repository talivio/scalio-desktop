//! SemVer with the two liberties of 0.3.x: a leading `v` and a missing patch number.

use std::cmp::Ordering;

use semver::{BuildMetadata, Version};

/// Build metadata is dropped; it plays no part in precedence.
pub(super) fn parse(text: &str) -> Option<Version> {
    let text = text.trim();
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    let (core, rest) = text.split_at(text.find(['-', '+']).unwrap_or(text.len()));
    let patch = if core.matches('.').count() == 1 { ".0" } else { "" };
    let mut version = Version::parse(&format!("{core}{patch}{rest}")).ok()?;
    version.build = BuildMetadata::EMPTY;
    Some(version)
}

/// An unreadable version sorts below every real one, so a garbled server value never looks newer.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    parse(a).cmp(&parse(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Ordering::{Equal, Greater, Less};

    #[test]
    fn versions_compare_by_semver_precedence() {
        for (a, b, expected) in [
            ("2.10.0", "2.9.0", Greater),
            ("2.6.0", "2.6.0", Equal),
            ("2.6.0", "2.6.0-beta.1", Greater),
            ("2.6.0-beta.2", "2.6.0-beta.10", Less),
            ("2.6.0-beta.1", "2.6.0-alpha.9", Greater),
            ("2.6.0-1", "2.6.0-beta", Less),
            ("2.6.0-beta", "2.6.0-beta.1", Less),
            ("2.6.0+abc", "2.6.0+def", Equal),
            ("v3.0", "2.99.99", Greater),
            ("1.0.0", "0.9.9", Greater),
            ("2.2.0", "2.1.1", Greater),
            ("2.1.10", "2.1.9", Greater),
            ("2.1", "2.1.0", Equal),
            ("garbage", "0.0.1", Less),
            ("garbage", "nonsense", Equal),
        ] {
            assert_eq!(compare_versions(a, b), expected, "{a} {b}");
            assert_eq!(compare_versions(b, a), expected.reverse(), "{b} {a}");
        }
    }

    #[test]
    fn malformed_versions_do_not_parse() {
        for text in ["", "2", "2.6.0.1", "02.6.0", "2.6.0-", "2.6.0-beta.01", "2.6.x", "latest"] {
            assert!(parse(text).is_none(), "{text}");
        }
    }
}
