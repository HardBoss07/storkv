//! Benchmark error and result types.

use std::path::PathBuf;

/// Error returned by the benchmark harness.
#[derive(Debug, thiserror::Error)]
pub enum BenchError {
    /// An invalid command line value.
    #[error("{0}")]
    Invalid(String),
    /// A command line value is missing or invalid.
    #[error(transparent)]
    Clap(#[from] clap::Error),
    /// A file system operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The embedded engine returned an error.
    #[error(transparent)]
    Core(#[from] storkv_core::StorkvError),
    /// The native client returned an error.
    #[error(transparent)]
    Client(#[from] storkv_client::ClientError),
    /// A JSON encoding or decoding operation failed.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// An external command failed.
    #[error("command `{program}` failed: {detail}")]
    Command {
        /// Command name.
        program: String,
        /// Failure detail.
        detail: String,
    },
    /// A report could not be written.
    #[error("cannot write report to {path}: {source}")]
    Report {
        /// Target path.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
}

/// Result type of the benchmark harness.
pub type Result<T> = std::result::Result<T, BenchError>;
