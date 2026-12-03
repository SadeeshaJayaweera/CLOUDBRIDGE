use serde::Serialize;
use thiserror::Error;

/// Typed application error returned across Tauri IPC boundaries.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Security error: {0}")]
    Security(String),

    #[error("Rclone engine error: {0}")]
    Rclone(String),

    #[error("Provider error: {0}")]
    Provider(String),

    #[error("Operation not supported: {0}")]
    NotSupported(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerializedError {
    pub code: &'static str,
    pub message: String,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let code = match self {
            AppError::Database(_) => "DATABASE_ERROR",
            AppError::Validation(_) => "VALIDATION_ERROR",
            AppError::Security(_) => "SECURITY_ERROR",
            AppError::Rclone(_) => "RCLONE_ERROR",
            AppError::Provider(_) => "PROVIDER_ERROR",
            AppError::NotSupported(_) => "NOT_SUPPORTED",
            AppError::Internal(_) => "INTERNAL_ERROR",
        };
        SerializedError {
            code,
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
