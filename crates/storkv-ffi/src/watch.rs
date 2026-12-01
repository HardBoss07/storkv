//! Watch stream entry points for the C ABI.

use std::time::Duration;

use storkv_sdk::WatchEventKind;

use crate::error::{clear_error, fail_with, failure, guard_status, guard_void};
use crate::handles::{
    WatchHandle, drop_watch, exec, scope_from_raw, watch_from_raw, watch_into_raw,
};
use crate::memory::bytes_to_ffi;
use crate::types::{
    StorkvBytes, StorkvEventKind, StorkvScopeHandle, StorkvSlice, StorkvStatus, StorkvWatchEvent,
    StorkvWatchHandle,
};

type WatchItem = Option<Result<storkv_sdk::WatchEvent, storkv_sdk::SdkError>>;

enum NextOutcome {
    Ready(Option<WatchItem>),
    Closed,
}

const fn empty_event() -> StorkvWatchEvent {
    StorkvWatchEvent {
        kind: StorkvEventKind::Put,
        scope_id: 0,
        seq: 0,
        key: StorkvBytes::EMPTY,
        value: StorkvBytes::EMPTY,
    }
}

/// Open a watch stream for every key with a prefix.
///
/// # Safety
///
/// `scope` must be a live scope handle, `prefix` must reference readable bytes,
/// and `out_watch` must point to writable storage for one watch handle pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_watch_prefix(
    scope: *mut StorkvScopeHandle,
    prefix: StorkvSlice,
    out_watch: *mut *mut StorkvWatchHandle,
) -> StorkvStatus {
    guard_status(|| {
        if out_watch.is_null() || !out_watch.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out watch handle is invalid");
        }
        // SAFETY: `out_watch` is non-null, aligned, and writable (checked above).
        unsafe { *out_watch = std::ptr::null_mut() };
        if scope.is_null() {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        }
        // SAFETY: The caller guarantees that the prefix references readable
        // bytes.
        let prefix = match unsafe { prefix.try_as_bytes() } {
            Ok(prefix) => prefix,
            Err(status) => return failure(status, "prefix slice is invalid"),
        };
        let Some(handle) = scope_from_raw(scope) else {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        };
        match exec(&handle.runtime, handle.scope.watch_prefix(prefix)) {
            Ok(stream) => {
                clear_error();
                // SAFETY: `out_watch` is non-null, aligned, and writable.
                unsafe {
                    *out_watch = watch_into_raw(WatchHandle {
                        runtime: handle.runtime.clone(),
                        stream: tokio::sync::Mutex::new(stream),
                        cancel: tokio::sync::Notify::new(),
                    });
                };
                StorkvStatus::Ok
            }
            Err(error) => fail_with(&error),
        }
    })
}

/// Receive the next watch event.
///
/// A `timeout_ms` of zero waits indefinitely. On success the caller owns
/// `out_event` and must release `key` and `value` with `storkv_bytes_free`.
///
/// # Safety
///
/// `watch` must be a live watch handle and `out_event` must point to writable
/// storage for one event.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_watch_next(
    watch: *mut StorkvWatchHandle,
    out_event: *mut StorkvWatchEvent,
    timeout_ms: u64,
) -> StorkvStatus {
    guard_status(|| {
        if watch.is_null() {
            return failure(StorkvStatus::NullPointer, "watch handle is null");
        }
        if out_event.is_null() || !out_event.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out_event is invalid");
        }
        // SAFETY: `out_event` is non-null, aligned, and writable (checked above).
        unsafe { *out_event = empty_event() };
        let Some(handle) = watch_from_raw(watch) else {
            return failure(StorkvStatus::Watch, "watch handle is closed");
        };
        let timed = next_with_timeout(&handle, timeout_ms);
        match exec(&handle.runtime, timed) {
            NextOutcome::Closed => failure(StorkvStatus::Watch, "watch handle is closed"),
            NextOutcome::Ready(Some(Some(Ok(event)))) => {
                clear_error();
                let kind = match event.kind {
                    WatchEventKind::Put => StorkvEventKind::Put,
                    WatchEventKind::Delete => StorkvEventKind::Delete,
                    WatchEventKind::DropScope => StorkvEventKind::DropScope,
                    WatchEventKind::Expired => StorkvEventKind::Expired,
                };
                // SAFETY: `out_event` is non-null, aligned, and writable.
                unsafe {
                    *out_event = StorkvWatchEvent {
                        kind,
                        scope_id: event.scope_id,
                        seq: event.seq,
                        key: bytes_to_ffi(Some(event.key)),
                        value: bytes_to_ffi(event.value),
                    }
                };
                StorkvStatus::Ok
            }
            NextOutcome::Ready(Some(Some(Err(error)))) => fail_with(&error),
            NextOutcome::Ready(Some(None)) => failure(StorkvStatus::Watch, "watch stream ended"),
            NextOutcome::Ready(None) => failure(StorkvStatus::Timeout, "watch timed out"),
        }
    })
}

async fn next_with_timeout(handle: &WatchHandle, timeout_ms: u64) -> NextOutcome {
    let wait = async {
        let mut guard = handle.stream.lock().await;
        guard.next().await
    };
    let deadline = async {
        if timeout_ms == 0 {
            Some(wait.await)
        } else {
            tokio::time::timeout(Duration::from_millis(timeout_ms), wait)
                .await
                .ok()
        }
    };
    tokio::select! {
        () = handle.cancel.notified() => NextOutcome::Closed,
        value = deadline => NextOutcome::Ready(value),
    }
}

/// Close a watch handle.
///
/// # Safety
///
/// `watch` must come from [`storkv_watch_prefix`]. Do not use it after
/// this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_watch_close(watch: *mut StorkvWatchHandle) {
    guard_void(|| drop_watch(watch));
}
