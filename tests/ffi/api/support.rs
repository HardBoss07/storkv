use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use storkv_ffi::{StorkvBytes, StorkvEntries, StorkvSlice, storkv_bytes_free, storkv_entries_free};

static COUNTER: AtomicU64 = AtomicU64::new(1);

pub(super) struct TempDir {
    pub(super) path: PathBuf,
}

impl TempDir {
    pub(super) fn new(prefix: &str) -> Self {
        let count = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "storkv_ffi_test_{}_{}_{}",
            prefix,
            std::process::id(),
            count
        ));
        let _ = std::fs::remove_dir_all(&path);
        if let Err(error) = std::fs::create_dir_all(&path) {
            panic!("create temp dir: {error}");
        }
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(super) const fn slice(bytes: &[u8]) -> StorkvSlice {
    StorkvSlice {
        data: bytes.as_ptr(),
        len: bytes.len(),
    }
}

pub(super) unsafe fn take_bytes(bytes: StorkvBytes) -> Vec<u8> {
    if bytes.data.is_null() {
        return Vec::new();
    }
    let owned = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) }.to_vec();
    unsafe { storkv_bytes_free(bytes) };
    owned
}

pub(super) unsafe fn take_entries(entries: StorkvEntries) -> Vec<(Vec<u8>, Vec<u8>)> {
    if entries.entries.is_null() {
        return Vec::new();
    }
    let slice = unsafe { std::slice::from_raw_parts(entries.entries, entries.len) };
    let mut owned = Vec::with_capacity(entries.len);
    for entry in slice {
        let key = unsafe { std::slice::from_raw_parts(entry.key.data, entry.key.len) }.to_vec();
        let value =
            unsafe { std::slice::from_raw_parts(entry.value.data, entry.value.len) }.to_vec();
        owned.push((key, value));
    }
    unsafe { storkv_entries_free(entries) };
    owned
}
