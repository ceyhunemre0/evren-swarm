use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("configuration error: {0}")]
    Config(String),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("worker not found")]
    NotFound,
    #[error("worker is still queued or running; result is available after completion")]
    ResultNotReady,
    #[error("workspace is outside the configured root: {}", .0.display())]
    Workspace(PathBuf),
    #[error("external command failed: {0}")]
    Process(String),
    #[error("provider check failed: {0}")]
    Provider(String),
    #[error("I/O error")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
