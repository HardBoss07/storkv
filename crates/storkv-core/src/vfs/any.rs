//! Runtime-selected virtual filesystem wrapper.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::error::Result;

use super::memory::InMemoryFs;
use super::traits::{File, FileSystem};

/// Filesystem selector that routes each operation to disk or RAM.
///
/// The database root uses the selected variant. A single database can route
/// individual scopes to the memory variant for per-scope residency.
pub enum AnyFs<FS: FileSystem> {
    /// Forward every call to the wrapped disk filesystem.
    Disk(FS),
    /// Keep every file in RAM.
    Memory(InMemoryFs),
}

impl<FS: FileSystem> AnyFs<FS> {
    /// Return true when the selector uses the memory backend.
    pub const fn is_memory(&self) -> bool {
        matches!(self, Self::Memory(_))
    }
}

impl<FS: FileSystem> FileSystem for AnyFs<FS> {
    fn open_file(&self, path: &Path) -> Result<Box<dyn File>> {
        match self {
            Self::Disk(inner) => inner.open_file(path),
            Self::Memory(inner) => inner.open_file(path),
        }
    }

    fn create_file(&self, path: &Path) -> Result<Box<dyn File>> {
        match self {
            Self::Disk(inner) => inner.create_file(path),
            Self::Memory(inner) => inner.create_file(path),
        }
    }

    fn append_file(&self, path: &Path) -> Result<Box<dyn File>> {
        match self {
            Self::Disk(inner) => inner.append_file(path),
            Self::Memory(inner) => inner.append_file(path),
        }
    }

    fn create_dir_all(&self, path: &Path) -> Result<()> {
        match self {
            Self::Disk(inner) => inner.create_dir_all(path),
            Self::Memory(inner) => inner.create_dir_all(path),
        }
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        match self {
            Self::Disk(inner) => inner.remove_file(path),
            Self::Memory(inner) => inner.remove_file(path),
        }
    }

    fn remove_dir_all(&self, path: &Path) -> Result<()> {
        match self {
            Self::Disk(inner) => inner.remove_dir_all(path),
            Self::Memory(inner) => inner.remove_dir_all(path),
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<()> {
        match self {
            Self::Disk(inner) => inner.rename(from, to),
            Self::Memory(inner) => inner.rename(from, to),
        }
    }

    fn exists(&self, path: &Path) -> bool {
        match self {
            Self::Disk(inner) => inner.exists(path),
            Self::Memory(inner) => inner.exists(path),
        }
    }

    fn hard_link(&self, src: &Path, dst: &Path) -> Result<()> {
        match self {
            Self::Disk(inner) => inner.hard_link(src, dst),
            Self::Memory(inner) => inner.hard_link(src, dst),
        }
    }

    fn sync_dir(&self, path: &Path) -> Result<()> {
        match self {
            Self::Disk(inner) => inner.sync_dir(path),
            Self::Memory(inner) => inner.sync_dir(path),
        }
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<PathBuf>> {
        match self {
            Self::Disk(inner) => inner.read_dir(path),
            Self::Memory(inner) => inner.read_dir(path),
        }
    }

    fn file_size(&self, path: &Path) -> Result<u64> {
        match self {
            Self::Disk(inner) => inner.file_size(path),
            Self::Memory(inner) => inner.file_size(path),
        }
    }

    fn memory_view(&self) -> Option<Arc<Self>> {
        match self {
            Self::Disk(_) | Self::Memory(_) => {
                Some(Arc::new(Self::Memory(InMemoryFs::new())))
            }
        }
    }
}
