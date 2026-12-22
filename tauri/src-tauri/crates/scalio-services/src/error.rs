//! One error type with stable codes; the UI translates the code.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

/// Never carries a token, a file path or a URL.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("the network client could not be set up")]
    NetworkSetup,
    /// Transport failure, server fault or an answer that is not the expected JSON.
    #[error("the server could not be reached")]
    NetworkUnreachable,

    #[error("a file could not be written ({kind})")]
    StorageWriteFailed { kind: String },

    #[error("the link is not allowed")]
    LinkNotAllowed,

    #[error("the update manifest is not valid ({field})")]
    UpdateBadManifest { field: &'static str },
    #[error("there is no update to download")]
    UpdateNoDownload,
    #[error("the update has no checksum")]
    UpdateNoChecksum,
    #[error("the update signature could not be verified")]
    UpdateBadSignature,
    #[error("the update address is not a Talivio address")]
    UpdateUntrustedHost,
    #[error("the update download did not finish")]
    UpdateDownloadFailed,
    #[error("the update checksum does not match")]
    UpdateHashMismatch,
    #[error("the installer could not be started")]
    UpdateInstallFailed,
    #[error("not a version number")]
    UpdateBadVersion,
}

impl Error {
    /// Stable identifier for the UI.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NetworkSetup => "network.setup_failed",
            Self::NetworkUnreachable => "network.unreachable",
            Self::StorageWriteFailed { .. } => "storage.write_failed",
            Self::LinkNotAllowed => "link.not_allowed",
            Self::UpdateBadManifest { .. } => "update.bad_manifest",
            Self::UpdateNoDownload => "update.no_download",
            Self::UpdateNoChecksum => "update.no_checksum",
            Self::UpdateBadSignature => "update.bad_signature",
            Self::UpdateUntrustedHost => "update.untrusted_host",
            Self::UpdateDownloadFailed => "update.download_failed",
            Self::UpdateHashMismatch => "update.hash_mismatch",
            Self::UpdateInstallFailed => "update.install_failed",
            Self::UpdateBadVersion => "update.bad_version",
        }
    }

    /// 0 means the request never got an answer.
    pub fn status(&self) -> Option<u16> {
        matches!(self, Self::NetworkUnreachable).then_some(0)
    }

    pub(crate) fn write(error: &std::io::Error) -> Self {
        Self::StorageWriteFailed { kind: error.kind().to_string() }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("Error", 2)?;
        out.serialize_field("code", self.code())?;
        out.serialize_field("status", &self.status())?;
        out.end()
    }
}
