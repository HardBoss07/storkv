//! Archive framing, compression, and entry collection.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{Result, StorkvError};

use super::super::config::BackupCompression;
use super::super::manifest::{BackupFileKind, MANIFEST_FILENAME, manifest_path_string};
use super::{ARCHIVE_MAGIC, ARCHIVE_VERSION, ENTRY_END, ENTRY_OTHER, ENTRY_WAL};

/// Compression tag for an uncompressed payload.
const COMPRESSION_NONE: u8 = 0;
/// Compression tag for a Zstandard payload.
const COMPRESSION_ZSTD: u8 = 1;
/// Compression tag for an LZ4 payload.
const COMPRESSION_LZ4: u8 = 2;
/// Zstandard compression level used for backup payloads.
const ZSTD_COMPRESSION_LEVEL: i32 = 3;
/// Streaming read buffer size for archive payloads.
const COPY_BUFFER_LEN: usize = 64 * 1024;

/// Source of one archive entry.
#[derive(Clone)]
pub(super) enum EntrySource {
    /// Read the bytes from a file on disk.
    File(PathBuf),
    /// Use bytes already in memory.
    Bytes(Vec<u8>),
}

/// One archive entry: kind, manifest path, and byte source.
pub(super) type ArchiveEntry = (u8, String, EntrySource);

fn sink_error(detail: impl std::fmt::Display) -> StorkvError {
    StorkvError::BackupSink {
        sink: "command-pipe".into(),
        detail: detail.to_string(),
    }
}

/// Write a complete archive to `writer` without buffering the whole tree.
///
/// # Errors
///
/// Returns an error when a source file cannot be read or the writer fails.
pub(super) fn write_archive<W: Write>(
    writer: &mut W,
    compression: BackupCompression,
    entries: &[ArchiveEntry],
) -> Result<()> {
    writer.write_all(ARCHIVE_MAGIC)?;
    writer.write_all(&ARCHIVE_VERSION.to_le_bytes())?;
    match compression {
        BackupCompression::None => {
            writer.write_all(&[COMPRESSION_NONE])?;
            write_entries(writer, entries)
        }
        BackupCompression::Zstd => {
            writer.write_all(&[COMPRESSION_ZSTD])?;
            let mut encoder = zstd::stream::write::Encoder::new(writer, ZSTD_COMPRESSION_LEVEL)
                .map_err(sink_error)?;
            write_entries(&mut encoder, entries)?;
            encoder.finish().map_err(sink_error)?;
            Ok(())
        }
        BackupCompression::Lz4 => {
            writer.write_all(&[COMPRESSION_LZ4])?;
            let mut encoder = lz4_flex::frame::FrameEncoder::new(writer);
            write_entries(&mut encoder, entries)?;
            encoder.finish().map_err(sink_error)?;
            Ok(())
        }
    }
}

fn write_entries<W: Write>(writer: &mut W, entries: &[ArchiveEntry]) -> Result<()> {
    for (kind, path, source) in entries {
        let path_bytes = path.as_bytes();
        let path_len = u32::try_from(path_bytes.len())
            .map_err(|_| sink_error("archive entry path is too long"))?;
        let (length, checksum) = source_signature(source)?;
        writer.write_all(&[*kind])?;
        writer.write_all(&path_len.to_be_bytes())?;
        writer.write_all(path_bytes)?;
        writer.write_all(&length.to_le_bytes())?;
        writer.write_all(&checksum.to_le_bytes())?;
        source.write_to(writer)?;
    }
    writer.write_all(&[ENTRY_END])?;
    Ok(())
}

fn source_signature(source: &EntrySource) -> Result<(u64, u32)> {
    match source {
        EntrySource::Bytes(bytes) => Ok((
            u64::try_from(bytes.len()).map_err(|_| sink_error("entry too large"))?,
            crate::format::compute_crc32c(bytes),
        )),
        EntrySource::File(path) => {
            let mut file = std::fs::File::open(path)?;
            let mut checksum = 0u32;
            let mut buffer = vec![0u8; COPY_BUFFER_LEN];
            let mut length = 0u64;
            loop {
                let read = file.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                checksum = crc32c::crc32c_append(checksum, &buffer[..read]);
                length = length.saturating_add(read as u64);
            }
            Ok((length, checksum))
        }
    }
}

impl EntrySource {
    fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        match self {
            EntrySource::Bytes(bytes) => writer.write_all(bytes)?,
            EntrySource::File(path) => {
                let mut file = std::fs::File::open(path)?;
                std::io::copy(&mut file, writer)?;
            }
        }
        Ok(())
    }
}

/// Collect every regular file under `directory` without following symlinks.
///
/// # Errors
///
/// Returns `StorkvError::BackupCorruption` for a symbolic link or a special
/// file, and an I/O error when a directory cannot be read.
pub(super) fn collect_entries(
    root: &Path,
    directory: &Path,
    entries: &mut Vec<ArchiveEntry>,
) -> Result<()> {
    let mut children = std::fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
    children.sort_by_key(|entry| entry.path());
    for child in children {
        let path = child.path();
        let metadata = std::fs::symlink_metadata(&path)?;
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            return Err(StorkvError::BackupCorruption {
                path: path.display().to_string(),
                detail: "symbolic link in backup tree".into(),
            });
        }
        if file_type.is_dir() {
            collect_entries(root, &path, entries)?;
            continue;
        }
        if !file_type.is_file() {
            return Err(StorkvError::BackupCorruption {
                path: path.display().to_string(),
                detail: "unsupported file type in backup tree".into(),
            });
        }
        let relative_path = path.strip_prefix(root).map_err(|error| {
            StorkvError::InvalidOperation(format!("backup path not under root: {error}"))
        })?;
        let relative_name = manifest_path_string(relative_path);
        if relative_name.ends_with(".crc32c")
            || relative_name == MANIFEST_FILENAME
            || relative_name.ends_with(".manifest.json")
        {
            continue;
        }
        let kind = match BackupFileKind::from_relative_path(relative_path) {
            BackupFileKind::Wal => ENTRY_WAL,
            _ => ENTRY_OTHER,
        };
        entries.push((kind, relative_name, EntrySource::File(path)));
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn collect_entries_rejects_symlinks() {
        let root = std::env::temp_dir().join(format!(
            "storkv_archive_symlink_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&root).expect("create root");
        std::fs::write(root.join("regular"), b"data").expect("write regular file");
        symlink("/etc/passwd", root.join("escape")).expect("create symlink");

        let mut entries = Vec::new();
        let error = collect_entries(&root, &root, &mut entries).expect_err("symlink rejected");
        assert!(matches!(error, StorkvError::BackupCorruption { .. }));

        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
