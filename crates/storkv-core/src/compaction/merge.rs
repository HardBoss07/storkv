//! Streaming k-way merge over compaction source `SSTables`.
//!
//! Each source is read one data block at a time. The merge keeps one buffered
//! entry per source plus a binary heap of those entries, so peak memory is one
//! block per source instead of the whole source set.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use bytes::Bytes;

use crate::error::Result;
use crate::format::InternalKey;
use crate::manifest::SstFileMeta;
use crate::scope::Scope;
use crate::sstable::{BlockCache, SstReader};
use crate::vfs::{File, FileSystem};
use std::sync::Arc;

struct Cursor {
    reader: SstReader,
    file: Box<dyn File>,
    sst_id: u64,
    block_index: usize,
    buffer: std::vec::IntoIter<(Bytes, Bytes)>,
}

impl Cursor {
    fn next_entry(&mut self, cache: &BlockCache, scope_id: u32) -> Result<Option<(Bytes, Bytes)>> {
        loop {
            if let Some(entry) = self.buffer.next() {
                return Ok(Some(entry));
            }
            if self.block_index >= self.reader.index.entries.len() {
                return Ok(None);
            }
            let handle = self.reader.index.entries[self.block_index].handle;
            self.block_index += 1;
            let block = self.reader.read_data_block_cached(
                &mut self.file,
                cache,
                scope_id,
                self.sst_id,
                handle,
                false,
            )?;
            self.buffer = block.entries()?.into_iter();
        }
    }
}

/// Merge every source `SSTable` in key order and call `emit` for each entry.
///
/// The callback runs once per unique internal key. The engine emits identical keys from more
/// than one source once.
///
/// # Errors
///
/// Returns an error when a source file fails to open or decode. Returns the
/// first error from `emit`.
pub(super) fn merge_source_entries<FS: FileSystem>(
    scope: &Arc<Scope<FS>>,
    sources: &[SstFileMeta],
    mut emit: impl FnMut(InternalKey, Bytes) -> Result<()>,
) -> Result<()> {
    let mut cursors = Vec::with_capacity(sources.len());
    let mut heap: BinaryHeap<Reverse<(Bytes, usize, Bytes)>> = BinaryHeap::new();

    for metadata in sources {
        let sst_path = scope
            .scope_dir
            .join(format!("{:016x}.sst", metadata.file_num));
        let mut file = scope.fs.open_file(&sst_path)?;
        let reader = SstReader::open_cached(
            &mut file,
            &scope.block_cache,
            scope.scope_id,
            metadata.file_num,
            false,
        )?;
        cursors.push(Cursor {
            reader,
            file,
            sst_id: metadata.file_num,
            block_index: 0,
            buffer: Vec::new().into_iter(),
        });
    }

    for (index, cursor) in cursors.iter_mut().enumerate() {
        if let Some((key, value)) = cursor.next_entry(&scope.block_cache, scope.scope_id)? {
            heap.push(Reverse((key, index, value)));
        }
    }

    let mut last_key: Option<Bytes> = None;
    while let Some(Reverse((key, index, value))) = heap.pop() {
        if last_key.as_deref() != Some(key.as_ref()) {
            if let Some(internal_key) = InternalKey::decode(key.clone()) {
                emit(internal_key, value)?;
            }
            last_key = Some(key);
        }
        if let Some((next_key, next_value)) =
            cursors[index].next_entry(&scope.block_cache, scope.scope_id)?
        {
            heap.push(Reverse((next_key, index, next_value)));
        }
    }

    Ok(())
}
