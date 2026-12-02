//! Pool and scope entry points for the C ABI.

use std::ffi::{CStr, c_char};

use crate::error::{clear_error, fail_with, failure, guard_status, guard_void};
use crate::handles::{
    PoolHandle, ScopeHandle, build_runtime, drop_pool, drop_scope, exec, pool_from_raw,
    pool_into_raw, scope_into_raw,
};
use crate::types::{StorkvPoolConfig, StorkvPoolHandle, StorkvScopeHandle, StorkvStatus};

/// Read a NUL-terminated UTF-8 string from the caller.
///
/// # Errors
///
/// Returns [`StorkvStatus::NullPointer`] when the pointer is null. Returns
/// [`StorkvStatus::InvalidArgument`] when the pointer has a misaligned address or the text
/// is not valid UTF-8.
fn c_string(pointer: *const c_char) -> Result<String, StorkvStatus> {
    if pointer.is_null() {
        return Err(StorkvStatus::NullPointer);
    }
    if !pointer.is_aligned() {
        return Err(StorkvStatus::InvalidArgument);
    }
    // SAFETY: The caller guarantees a NUL-terminated string. Alignment was
    // checked above.
    let text = unsafe { CStr::from_ptr(pointer) };
    text.to_str()
        .map_or(Err(StorkvStatus::InvalidArgument), |text| {
            Ok(text.to_owned())
        })
}

/// Open a pooled connection to an embedded or networked `StorKV` backend.
///
/// # Safety
///
/// `uri` must be a valid NUL-terminated string. `config` may be null. `out`
/// must point to writable storage for one handle pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_pool_open(
    uri: *const c_char,
    config: *const StorkvPoolConfig,
    out: *mut *mut StorkvPoolHandle,
) -> StorkvStatus {
    guard_status(|| {
        if out.is_null() || !out.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out pool handle is invalid");
        }
        // SAFETY: `out` is non-null, aligned, and writable (checked above).
        unsafe { *out = std::ptr::null_mut() };
        let uri = match c_string(uri) {
            Ok(uri) => uri,
            Err(status) => return failure(status, "uri is null or invalid"),
        };
        let config = if config.is_null() {
            StorkvPoolConfig::default()
        } else if !config.is_aligned() {
            return failure(StorkvStatus::InvalidArgument, "config is misaligned");
        } else {
            // SAFETY: The caller guarantees a readable config value.
            unsafe { *config }
        };
        let runtime = match build_runtime() {
            Ok(runtime) => runtime,
            Err(error) => return failure(StorkvStatus::Internal, error.to_string()),
        };
        match exec(
            &runtime,
            storkv_sdk::StorkvPool::connect_with(&uri, config.to_options()),
        ) {
            Ok(pool) => {
                clear_error();
                let handle = pool_into_raw(PoolHandle { runtime, pool });
                // SAFETY: `out` is non-null, aligned, and writable (checked above).
                unsafe { *out = handle };
                StorkvStatus::Ok
            }
            Err(error) => fail_with(&error),
        }
    })
}

/// Close a pool handle.
///
/// # Safety
///
/// `pool` must come from [`storkv_pool_open`]. Do not use it after this
/// call. Scope handles opened from the pool remain valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_pool_close(pool: *mut StorkvPoolHandle) {
    guard_void(|| {
        let Some(handle) = pool_from_raw(pool) else {
            return;
        };
        exec(&handle.runtime, handle.pool.close());
        drop_pool(pool);
    });
}

/// Report whether a pool is closed.
///
/// # Safety
///
/// `pool` must be a live pool handle and `out_closed` must point to writable
/// storage for one integer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_pool_is_closed(
    pool: *mut StorkvPoolHandle,
    out_closed: *mut i32,
) -> StorkvStatus {
    guard_status(|| {
        if pool.is_null() {
            return failure(StorkvStatus::NullPointer, "pool handle is null");
        }
        if out_closed.is_null() || !out_closed.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out_closed is invalid");
        }
        // SAFETY: `out_closed` is non-null, aligned, and writable (checked above).
        unsafe { *out_closed = 0 };
        let Some(handle) = pool_from_raw(pool) else {
            return failure(StorkvStatus::NullPointer, "pool handle is closed");
        };
        // SAFETY: `out_closed` is non-null, aligned, and writable (checked above).
        unsafe { *out_closed = i32::from(handle.pool.is_closed()) };
        clear_error();
        StorkvStatus::Ok
    })
}

/// Open a lightweight handle for one scope.
///
/// # Safety
///
/// `pool` must be a live pool handle, `name` must be a valid NUL-terminated
/// string, and `out` must point to writable storage for one handle pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_scope_open(
    pool: *mut StorkvPoolHandle,
    name: *const c_char,
    out: *mut *mut StorkvScopeHandle,
) -> StorkvStatus {
    guard_status(|| {
        if out.is_null() || !out.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out scope handle is invalid");
        }
        // SAFETY: `out` is non-null, aligned, and writable (checked above).
        unsafe { *out = std::ptr::null_mut() };
        if pool.is_null() {
            return failure(StorkvStatus::NullPointer, "pool handle is null");
        }
        let name = match c_string(name) {
            Ok(name) => name,
            Err(status) => return failure(status, "scope name is null or invalid"),
        };
        let Some(handle) = pool_from_raw(pool) else {
            return failure(StorkvStatus::NullPointer, "pool handle is null");
        };
        let scope = handle.pool.scope(name);
        clear_error();
        // SAFETY: `out` is non-null, aligned, and writable (checked above).
        unsafe {
            *out = scope_into_raw(ScopeHandle {
                runtime: handle.runtime.clone(),
                scope,
            });
        };
        StorkvStatus::Ok
    })
}

/// Close a scope handle.
///
/// # Safety
///
/// `scope` must come from [`storkv_scope_open`]. Do not use it after this
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_scope_close(scope: *mut StorkvScopeHandle) {
    guard_void(|| drop_scope(scope));
}
