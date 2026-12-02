//! External process backup sink.
use std::path::Path;
use std::time::Duration;

use parking_lot::Mutex;

use crate::error::{Result, StorkvError};

use super::config::BackupCompression;
use super::manifest::{BackupManifest, MANIFEST_FILENAME};
use super::sink::{BackupSink, PruneReport, RetentionPlan, SinkKind, SinkStatus};

#[doc(hidden)]
pub mod archive;
mod process;

use archive::{ArchiveEntry, EntrySource};

/// Magic bytes of a command-pipe backup archive.
pub const ARCHIVE_MAGIC: &[u8; 8] = b"STORKBAK";
/// Version of the command-pipe archive format.
pub const ARCHIVE_VERSION: u16 = 1;
pub(super) const ENTRY_END: u8 = 0;
pub(super) const ENTRY_OTHER: u8 = 1;
pub(super) const ENTRY_WAL: u8 = 2;
pub(super) const ENTRY_MANIFEST: u8 = 3;
/// Default upper bound for one command-pipe backup run.
pub(super) const DEFAULT_COMMAND_TIMEOUT: Duration = Duration::from_secs(300);

/// Configuration of a [`CommandPipeSink`].
#[derive(Debug, Clone)]
pub struct CommandPipeSinkConfig {
    /// Program to start.
    pub program: String,
    /// Program arguments.
    pub args: Vec<String>,
    /// Compression codec for the archive payload.
    pub compression: BackupCompression,
    /// Upper bound for one backup run. `None` waits without a limit.
    pub timeout: Option<Duration>,
}

impl CommandPipeSinkConfig {
    /// Create a configuration for one program.
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            compression: BackupCompression::None,
            timeout: Some(DEFAULT_COMMAND_TIMEOUT),
        }
    }

    /// Set the program arguments.
    #[must_use]
    pub fn with_args(mut self, args: Vec<String>) -> Self {
        self.args = args;
        self
    }

    /// Set the archive compression codec.
    #[must_use]
    pub const fn with_compression(mut self, compression: BackupCompression) -> Self {
        self.compression = compression;
        self
    }

    /// Set the run timeout. `None` waits without a limit.
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }
}

/// Backup sink that sends an archive to a child process through stdin.
pub struct CommandPipeSink {
    config: CommandPipeSinkConfig,
    status: Mutex<SinkStatus>,
}

impl CommandPipeSink {
    /// Validate the command and create the sink.
    ///
    /// # Errors
    ///
    /// Returns `StorkvError::InvalidOperation` when the program is empty.
    pub fn new(config: CommandPipeSinkConfig) -> Result<Self> {
        if config.program.trim().is_empty() {
            return Err(StorkvError::InvalidOperation(
                "backup pipe command must not be empty".into(),
            ));
        }
        Ok(Self {
            config,
            status: Mutex::new(SinkStatus {
                kind: SinkKind::CommandPipe,
                last_error: None,
            }),
        })
    }

    fn record_error(&self, error: &StorkvError) {
        self.status.lock().last_error = Some(error.to_string());
    }

    fn clear_error(&self) {
        self.status.lock().last_error = None;
    }
}

impl BackupSink for CommandPipeSink {
    fn kind(&self) -> SinkKind {
        SinkKind::CommandPipe
    }

    fn publish_generation(&self, manifest: &BackupManifest, staged_dir: &Path) -> Result<()> {
        let result = (|| {
            let mut entries: Vec<ArchiveEntry> = Vec::new();
            archive::collect_entries(staged_dir, staged_dir, &mut entries)?;
            let manifest_bytes = serde_json::to_vec_pretty(manifest)
                .map_err(|error| StorkvError::Serialization(error.to_string()))?;
            entries.push((
                ENTRY_MANIFEST,
                MANIFEST_FILENAME.to_owned(),
                EntrySource::Bytes(manifest_bytes),
            ));
            entries.sort_by(|left, right| left.1.cmp(&right.1));
            process::run_child(self, &entries)
        })();
        match result {
            Ok(()) => {
                self.clear_error();
                Ok(())
            }
            Err(error) => {
                self.record_error(&error);
                Err(error)
            }
        }
    }

    fn ship_wal_segment(&self, manifest: &BackupManifest, source: &Path) -> Result<()> {
        let result = (|| {
            let file_name = source
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| StorkvError::InvalidOperation("WAL segment has no name".into()))?;
            let manifest_bytes = serde_json::to_vec_pretty(manifest)
                .map_err(|error| StorkvError::Serialization(error.to_string()))?;
            let entries = vec![
                (
                    ENTRY_MANIFEST,
                    format!("wal/{file_name}.manifest.json"),
                    EntrySource::Bytes(manifest_bytes),
                ),
                (
                    ENTRY_WAL,
                    format!("wal/{file_name}"),
                    EntrySource::File(source.to_path_buf()),
                ),
            ];
            process::run_child(self, &entries)
        })();
        match result {
            Ok(()) => {
                self.clear_error();
                Ok(())
            }
            Err(error) => {
                self.record_error(&error);
                Err(error)
            }
        }
    }

    fn prune(&self, _plan: &RetentionPlan) -> Result<PruneReport> {
        Ok(PruneReport::default())
    }

    fn status(&self) -> SinkStatus {
        self.status.lock().clone()
    }
}
