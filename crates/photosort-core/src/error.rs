use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PhotoSortError {
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Path safety violation: {0}")]
    PathSafetyViolation(String),

    #[error("Source directory does not exist: {0}")]
    SourceNotFound(PathBuf),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Operation cancelled by user")]
    Cancelled,

    #[error("Run not found: {0}")]
    RunNotFound(String),

    #[error("Integrity check failed: {0}")]
    HashMismatch(String),
}

pub type Result<T> = std::result::Result<T, PhotoSortError>;
