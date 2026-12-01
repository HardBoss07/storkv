//! Leveled L0 to L1 and L1 to deeper-level compaction policy.
use crate::error::Result;
use crate::format::{InternalKey, ValueType};
use crate::manifest::{EditRecord, SstFileMeta, VersionEdit};
use crate::scope::Scope;
use crate::sstable::{CompressionType, SstWriter};
use crate::types::{SequenceNumber, TimestampMs};
use crate::vfs::FileSystem;
use bytes::Bytes;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::merge::merge_source_entries;
use super::{Compactor, RateLimiter};

impl Compactor {
    /// Leveled compaction: merge the selected levels into one destination file.
    pub(super) fn compact_leveled<FS: FileSystem>(
        scope: &Arc<Scope<FS>>,
        gc_safe_seq: SequenceNumber,
        next_file_num: &AtomicU64,
        now_ms: TimestampMs,
        rate_limiter: Option<&RateLimiter>,
    ) -> Result<Option<VersionEdit>> {
        let Some((sources, target_level)) = super::leveled_select::select_sources(scope) else {
            return Ok(None);
        };
        let new_file_num = next_file_num.fetch_add(1, Ordering::SeqCst);
        let new_metadata = write_compacted_sstable(
            scope,
            new_file_num,
            target_level,
            &sources,
            gc_safe_seq,
            now_ms,
            rate_limiter,
        )?;

        let mut edit = VersionEdit::new();
        for (level, source) in &sources {
            edit.add(EditRecord::DeleteSstFile {
                scope_id: scope.scope_id,
                level: *level,
                file_num: source.file_num,
            });
        }
        if let Some(metadata) = &new_metadata {
            edit.add(EditRecord::AddSstFile(metadata.clone()));
        }

        apply_compaction_result(scope, &sources, new_metadata);
        Ok(Some(edit))
    }
}

fn write_compacted_sstable<FS: FileSystem>(
    scope: &Arc<Scope<FS>>,
    new_file_num: u64,
    target_level: u8,
    sources: &[(u8, SstFileMeta)],
    gc_safe_seq: SequenceNumber,
    now_ms: TimestampMs,
    rate_limiter: Option<&RateLimiter>,
) -> Result<Option<SstFileMeta>> {
    let new_sst_path = scope.scope_dir.join(format!("{new_file_num:016x}.sst"));
    let mut new_file = scope.fs.create_file(&new_sst_path)?;
    let mut writer = SstWriter::new(
        &mut new_file,
        scope.scope_id,
        target_level,
        CompressionType::Lz4,
        scope.options.prefix_bloom_len,
    );

    // Entries arrive newest-first per user key. A newer terminal version (a
    // value or point tombstone) makes older versions obsolete. A run of merge
    // operands is not terminal. The value or tombstone below the operands is
    // the base for `full_merge`. If it is dropped, the merge starts from
    // `None` and a counter can resolve to `"0"` after compaction.
    let mut current_user_key: Option<Bytes> = None;
    let mut seen_terminal = false;
    let mut emitted: usize = 0;
    let mut throttled_bytes: u64 = 0;
    let source_meta: Vec<SstFileMeta> = sources.iter().map(|(_, meta)| meta.clone()).collect();
    merge_source_entries(scope, &source_meta, |internal_key, value| {
        // F-06: an expired version stays visible to older MVCC snapshots. Drop
        // it only when no snapshot can still read it.
        if is_expired(&internal_key, now_ms) && internal_key.seq < gc_safe_seq.get() {
            return Ok(());
        }
        if current_user_key.as_ref() != Some(&internal_key.user_key) {
            current_user_key = Some(internal_key.user_key.clone());
            seen_terminal = false;
        }

        // Keep merge operands and range tombstones as inputs. Only a plain
        // value or point tombstone starts a new baseline and makes older
        // versions obsolete.
        let is_terminal = matches!(
            internal_key.value_type,
            ValueType::Value | ValueType::Tombstone
        );
        if is_terminal && seen_terminal && internal_key.seq < gc_safe_seq.get() {
            return Ok(());
        }

        let encoded_key = internal_key.encode();
        writer.add(
            &encoded_key,
            &internal_key.user_key,
            internal_key.seq,
            internal_key.expires_at_ms,
            internal_key.value_type == ValueType::Tombstone,
            &value,
        )?;
        emitted += 1;
        if is_terminal {
            seen_terminal = true;
        }
        if let Some(limiter) = rate_limiter {
            let written = writer.bytes_written();
            if written > throttled_bytes {
                limiter.throttle(usize::try_from(written - throttled_bytes).unwrap_or(usize::MAX));
                throttled_bytes = written;
            }
        }
        Ok(())
    })?;

    let (_footer, metadata, min_key, max_key) = writer.finish()?;
    if emitted == 0 {
        drop(new_file);
        scope.fs.remove_file(&new_sst_path)?;
        return Ok(None);
    }
    let file_size = new_file.file_size()?;
    if let Some(limiter) = rate_limiter {
        if file_size > throttled_bytes {
            limiter.throttle(usize::try_from(file_size - throttled_bytes).unwrap_or(usize::MAX));
        }
    }
    Ok(Some(SstFileMeta {
        scope_id: scope.scope_id,
        level: target_level,
        file_num: new_file_num,
        file_size,
        min_seq: metadata.min_seq,
        max_seq: metadata.max_seq,
        max_expires_at_ms: metadata.max_expires_at_ms,
        min_key,
        max_key,
    }))
}

/// Remove only the compacted inputs and add the new file.
///
/// L0 `SSTables` that a concurrent flush appended during compaction stay in
/// place. Their file numbers are not in `sources`.
fn apply_compaction_result<FS: FileSystem>(
    scope: &Arc<Scope<FS>>,
    sources: &[(u8, SstFileMeta)],
    new_metadata: Option<SstFileMeta>,
) {
    apply_to_levels(&scope.sst_levels, sources, new_metadata);
}

fn apply_to_levels(
    levels: &parking_lot::RwLock<std::collections::BTreeMap<u8, Vec<SstFileMeta>>>,
    sources: &[(u8, SstFileMeta)],
    new_metadata: Option<SstFileMeta>,
) {
    let compacted: HashSet<u64> = sources.iter().map(|(_, meta)| meta.file_num).collect();
    let mut levels = levels.write();
    for files in levels.values_mut() {
        files.retain(|file| !compacted.contains(&file.file_num));
    }
    if let Some(metadata) = new_metadata {
        levels.entry(metadata.level).or_default().push(metadata);
    }
}

const fn is_expired(internal_key: &InternalKey, now_ms: TimestampMs) -> bool {
    internal_key.expires_at_ms != 0 && internal_key.expires_at_ms <= now_ms.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::RwLock;
    use std::collections::BTreeMap;

    fn file(level: u8, file_num: u64) -> SstFileMeta {
        SstFileMeta {
            level,
            scope_id: 7,
            file_num,
            file_size: 1,
            min_seq: 1,
            max_seq: 1,
            max_expires_at_ms: 0,
            min_key: Bytes::from_static(b"a"),
            max_key: Bytes::from_static(b"z"),
        }
    }

    #[test]
    fn compaction_keeps_l0_files_appended_after_source_selection() {
        let levels = RwLock::new(BTreeMap::from([
            (0, vec![file(0, 1), file(0, 2)]),
            (1, vec![file(1, 3)]),
        ]));
        let sources = vec![(0, file(0, 1))];
        apply_to_levels(&levels, &sources, Some(file(1, 4)));

        let levels = levels.read();
        let l0: Vec<u64> = levels[&0].iter().map(|file| file.file_num).collect();
        assert_eq!(l0, vec![2], "a concurrent L0 flush must survive");
        let l1: Vec<u64> = levels[&1].iter().map(|file| file.file_num).collect();
        drop(levels);
        assert_eq!(l1, vec![3, 4]);
    }
}
