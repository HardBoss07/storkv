//! Scope read operations for the C ABI.

use crate::error::{clear_error, fail_with, failure, guard_status};
use crate::handles::{exec, scope_from_raw};
use crate::memory::{bytes_to_ffi, entries_to_ffi};
use crate::types::{StorkvBytes, StorkvEntries, StorkvScopeHandle, StorkvSlice, StorkvStatus};

/// Read one key from a scope.
///
/// # Safety
///
/// `scope` must be a live scope handle, `key` must reference readable bytes,
/// and `out_value` must point to writable storage for one byte buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_get(
    scope: *mut StorkvScopeHandle,
    key: StorkvSlice,
    out_value: *mut StorkvBytes,
) -> StorkvStatus {
    guard_status(|| {
        if scope.is_null() {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        }
        if out_value.is_null() || !out_value.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out_value is invalid");
        }
        // SAFETY: `out_value` is non-null, aligned, and writable (checked above).
        unsafe { *out_value = StorkvBytes::EMPTY };
        // SAFETY: The caller guarantees that the key references readable bytes.
        let key = match unsafe { key.try_as_bytes() } {
            Ok(key) => key,
            Err(status) => return failure(status, "key slice is invalid"),
        };
        let Some(handle) = scope_from_raw(scope) else {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        };
        match exec(&handle.runtime, handle.scope.get(key)) {
            Ok(value) => {
                clear_error();
                // SAFETY: `out_value` is non-null, aligned, and writable.
                unsafe { *out_value = bytes_to_ffi(value) };
                StorkvStatus::Ok
            }
            Err(error) => fail_with(error),
        }
    })
}

/// Report whether a key exists in a scope.
///
/// # Safety
///
/// `scope` must be a live scope handle, `key` must reference readable bytes,
/// and `out_exists` must point to writable storage for one integer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_exists(
    scope: *mut StorkvScopeHandle,
    key: StorkvSlice,
    out_exists: *mut i32,
) -> StorkvStatus {
    guard_status(|| {
        if scope.is_null() {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        }
        if out_exists.is_null() || !out_exists.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out_exists is invalid");
        }
        // SAFETY: `out_exists` is non-null, aligned, and writable (checked above).
        unsafe { *out_exists = 0 };
        // SAFETY: The caller guarantees that the key references readable bytes.
        let key = match unsafe { key.try_as_bytes() } {
            Ok(key) => key,
            Err(status) => return failure(status, "key slice is invalid"),
        };
        let Some(handle) = scope_from_raw(scope) else {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        };
        match exec(&handle.runtime, handle.scope.exists(key)) {
            Ok(exists) => {
                clear_error();
                // SAFETY: `out_exists` is non-null, aligned, and writable.
                unsafe { *out_exists = if exists { 1 } else { 0 } };
                StorkvStatus::Ok
            }
            Err(error) => fail_with(error),
        }
    })
}

/// Scan every key with a prefix.
///
/// # Safety
///
/// `scope` must be a live scope handle, `prefix` must reference readable
/// bytes, and `out_entries` must point to writable storage for one entry array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_scan_prefix(
    scope: *mut StorkvScopeHandle,
    prefix: StorkvSlice,
    out_entries: *mut StorkvEntries,
) -> StorkvStatus {
    guard_status(|| {
        if scope.is_null() {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        }
        if out_entries.is_null() || !out_entries.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out_entries is invalid");
        }
        // SAFETY: `out_entries` is non-null, aligned, and writable.
        unsafe { *out_entries = StorkvEntries::EMPTY };
        // SAFETY: The caller guarantees that the prefix references readable
        // bytes.
        let prefix = match unsafe { prefix.try_as_bytes() } {
            Ok(prefix) => prefix,
            Err(status) => return failure(status, "prefix slice is invalid"),
        };
        let Some(handle) = scope_from_raw(scope) else {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        };
        match exec(&handle.runtime, handle.scope.scan_prefix(prefix)) {
            Ok(entries) => {
                clear_error();
                // SAFETY: `out_entries` is non-null, aligned, and writable.
                unsafe { *out_entries = entries_to_ffi(entries) };
                StorkvStatus::Ok
            }
            Err(error) => fail_with(error),
        }
    })
}

/// Scan a half-open key range. A null bound pointer leaves that side open.
///
/// # Safety
///
/// `scope` must be a live scope handle, both slices must either be null or
/// reference readable bytes, and `out_entries` must point to writable storage
/// for one entry array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_scan_range(
    scope: *mut StorkvScopeHandle,
    start: StorkvSlice,
    end: StorkvSlice,
    out_entries: *mut StorkvEntries,
) -> StorkvStatus {
    guard_status(|| {
        if scope.is_null() {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        }
        if out_entries.is_null() || !out_entries.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out_entries is invalid");
        }
        // SAFETY: `out_entries` is non-null, aligned, and writable.
        unsafe { *out_entries = StorkvEntries::EMPTY };
        // SAFETY: The caller guarantees that both bounds are readable.
        let start = match unsafe { start.try_bound() } {
            Ok(start) => start,
            Err(status) => return failure(status, "range start is invalid"),
        };
        // SAFETY: See the start bound above.
        let end = match unsafe { end.try_bound() } {
            Ok(end) => end,
            Err(status) => return failure(status, "range end is invalid"),
        };
        let Some(handle) = scope_from_raw(scope) else {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        };
        match exec(&handle.runtime, handle.scope.scan_range(start, end)) {
            Ok(entries) => {
                clear_error();
                // SAFETY: `out_entries` is non-null, aligned, and writable.
                unsafe { *out_entries = entries_to_ffi(entries) };
                StorkvStatus::Ok
            }
            Err(error) => fail_with(error),
        }
    })
}
