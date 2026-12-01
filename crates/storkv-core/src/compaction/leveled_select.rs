//! Source selection for leveled compaction.

use crate::format::InternalKey;
use crate::manifest::SstFileMeta;
use crate::scope::Scope;
use crate::vfs::FileSystem;
use bytes::Bytes;
use std::sync::Arc;

use super::range_filter::select_overlapping;

/// Level that holds freshly flushed `SSTables`.
pub(super) const LEVEL_ZERO: u8 = 0;
/// First leveled destination.
pub(super) const LEVEL_ONE: u8 = 1;
/// L0 file count that starts an L0 compaction.
pub(super) const LEVEL_ZERO_TRIGGER: usize = 4;
/// L1 file count that starts an L1 compaction.
pub(super) const LEVEL_ONE_FILE_TRIGGER: usize = 8;
/// L1 byte size that starts an L1 compaction.
pub(super) const LEVEL_ONE_BYTE_TRIGGER: u64 = 256 * 1024 * 1024;

pub(super) fn needs_compaction<FS: FileSystem>(scope: &Scope<FS>, l0_trigger: usize) -> bool {
    let levels = scope.sst_levels.read();
    let l0_due = levels.get(&LEVEL_ZERO).map_or(0, Vec::len) >= l0_trigger.max(1);
    let l1 = levels.get(&LEVEL_ONE).map_or(&[][..], Vec::as_slice);
    let needed =
        l0_due || l1.len() >= LEVEL_ONE_FILE_TRIGGER || level_bytes(l1) >= LEVEL_ONE_BYTE_TRIGGER;
    drop(levels);
    needed
}

/// Choose the inputs and the destination level for one compaction.
///
/// An L0 trigger compacts the union of the L0 bounds. A heavy L1 compacts the
/// lowest L1 file. Both cases include every overlapping file in deeper levels,
/// so the destination level never holds overlapping key ranges.
pub(super) fn select_sources<FS: FileSystem>(
    scope: &Arc<Scope<FS>>,
) -> Option<(Vec<(u8, SstFileMeta)>, u8)> {
    let (start, end) = {
        let levels = scope.sst_levels.read();
        let l0 = levels.get(&LEVEL_ZERO).map_or(&[][..], Vec::as_slice);
        let bounds = if l0.len() >= LEVEL_ZERO_TRIGGER {
            level_bounds(l0)?
        } else {
            let l1 = levels.get(&LEVEL_ONE).map_or(&[][..], Vec::as_slice);
            if l1.len() < LEVEL_ONE_FILE_TRIGGER && level_bytes(l1) < LEVEL_ONE_BYTE_TRIGGER {
                return None;
            }
            let first = l1
                .iter()
                .min_by(|left, right| left.min_key.cmp(&right.min_key))?;
            file_bounds(first)?
        };
        drop(levels);
        bounds
    };
    let sources = select_overlapping(scope, start.as_deref(), end.as_deref());
    if sources.is_empty() {
        return None;
    }
    let target = sources
        .iter()
        .map(|(level, _)| *level)
        .max()
        .unwrap_or(LEVEL_ONE)
        .max(LEVEL_ONE);
    Some((sources, target))
}

fn level_bytes(files: &[SstFileMeta]) -> u64 {
    files.iter().map(|file| file.file_size).sum()
}

fn file_bounds(file: &SstFileMeta) -> Option<(Option<Bytes>, Option<Bytes>)> {
    let min_key = InternalKey::decode(file.min_key.clone())?;
    let max_key = InternalKey::decode(file.max_key.clone())?;
    Some((Some(min_key.user_key), Some(max_key.user_key)))
}

fn level_bounds(files: &[SstFileMeta]) -> Option<(Option<Bytes>, Option<Bytes>)> {
    let mut min: Option<Bytes> = None;
    let mut max: Option<Bytes> = None;
    for file in files {
        let (Some(file_min), Some(file_max)) = file_bounds(file)? else {
            continue;
        };
        min = Some(match min {
            Some(current) => current.min(file_min),
            None => file_min,
        });
        max = Some(match max {
            Some(current) => current.max(file_max),
            None => file_max,
        });
    }
    Some((min, max))
}
