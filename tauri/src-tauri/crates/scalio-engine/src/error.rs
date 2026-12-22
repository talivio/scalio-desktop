//! One error type with stable codes; the UI translates the code. Messages never carry a path.

use serde::{Serialize, Serializer};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("the engine program is missing")]
    EngineMissing,
    #[error("the engine models are missing")]
    ModelsMissing,
    #[error("no usable Vulkan graphics device")]
    NoGpu,
    #[error("the graphics card ran out of memory")]
    OutOfMemory,
    #[error("the engine failed")]
    EngineFailed,
    #[error("the source file no longer exists")]
    SourceMissing,
    #[error("the source file could not be read as an image")]
    SourceUnreadable,
    #[error("the result is too large for the chosen format")]
    TooLargeForFormat,
    #[error("the settings are not valid")]
    BadSettings,
    #[error("the result could not be written")]
    WriteFailed,
    #[error("cancelled")]
    Cancelled,
}

impl Error {
    pub fn code(self) -> &'static str {
        match self {
            Self::EngineMissing => "engine.missing",
            Self::ModelsMissing => "engine.models_missing",
            Self::NoGpu => "engine.no_gpu",
            Self::OutOfMemory => "engine.out_of_memory",
            Self::EngineFailed => "engine.failed",
            Self::SourceMissing => "source.missing",
            Self::SourceUnreadable => "source.unreadable",
            Self::TooLargeForFormat => "output.too_large",
            Self::BadSettings => "job.bad_settings",
            Self::WriteFailed => "output.write_failed",
            Self::Cancelled => "job.cancelled",
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}
