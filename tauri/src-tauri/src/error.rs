//! What a failed command rejects with: a stable code that the page translates.
use serde::Serialize;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
}

impl AppError {
    fn new(code: &'static str) -> Self {
        Self { code, status: None }
    }

    pub fn busy() -> Self {
        Self::new("busy")
    }

    pub fn bad_request() -> Self {
        Self::new("bad_request")
    }

    /// A worker panicked; the panic itself is in the log.
    pub fn internal() -> Self {
        Self::new("internal")
    }
}

impl From<scalio_engine::Error> for AppError {
    fn from(error: scalio_engine::Error) -> Self {
        Self::new(error.code())
    }
}

impl From<scalio_services::Error> for AppError {
    fn from(error: scalio_services::Error) -> Self {
        Self {
            status: error.status(),
            ..Self::new(error.code())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, to_value};

    #[test]
    fn a_plain_error_is_only_its_code() {
        assert_eq!(
            to_value(AppError::busy()).unwrap(),
            json!({ "code": "busy" })
        );
    }

    #[test]
    fn errors_of_both_crates_keep_their_code() {
        assert_eq!(
            to_value(AppError::from(scalio_engine::Error::NoGpu)).unwrap(),
            json!({ "code": "engine.no_gpu" })
        );
        assert_eq!(
            to_value(AppError::from(scalio_services::Error::NetworkUnreachable)).unwrap(),
            json!({ "code": "network.unreachable", "status": 0 })
        );
    }
}
