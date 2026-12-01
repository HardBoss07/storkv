//! Transaction write and rollback operations for the C ABI.

use std::time::Duration;

use crate::error::{clear_error, fail_with, failure, guard_status, guard_void};
use crate::handles::{drop_tx, exec, scope_from_raw, tx_from_raw};
use crate::types::{StorkvScopeHandle, StorkvSlice, StorkvStatus, StorkvTxHandle};

/// Buffer a key/value write inside a transaction.
///
/// # Safety
///
/// Both handles must be live and both slices must reference readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_put(
    tx: *mut StorkvTxHandle,
    scope: *mut StorkvScopeHandle,
    key: StorkvSlice,
    value: StorkvSlice,
) -> StorkvStatus {
    guard_status(|| write(tx, scope, key, value, None))
}

/// Buffer a key/value write with a time to live in milliseconds.
///
/// # Safety
///
/// Both handles must be live and both slices must reference readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_put_with_ttl(
    tx: *mut StorkvTxHandle,
    scope: *mut StorkvScopeHandle,
    key: StorkvSlice,
    value: StorkvSlice,
    ttl_ms: u64,
) -> StorkvStatus {
    guard_status(|| write(tx, scope, key, value, Some(Duration::from_millis(ttl_ms))))
}

fn write(
    tx: *mut StorkvTxHandle,
    scope: *mut StorkvScopeHandle,
    key: StorkvSlice,
    value: StorkvSlice,
    ttl: Option<Duration>,
) -> StorkvStatus {
    if tx.is_null() || scope.is_null() {
        return failure(StorkvStatus::NullPointer, "handle is null");
    }
    // SAFETY: The caller guarantees that the slices reference readable bytes.
    let key = match unsafe { key.try_as_bytes() } {
        Ok(key) => key,
        Err(status) => return failure(status, "key slice is invalid"),
    };
    // SAFETY: See the key conversion above.
    let value = match unsafe { value.try_as_bytes() } {
        Ok(value) => value,
        Err(status) => return failure(status, "value slice is invalid"),
    };
    let Some(tx_handle) = tx_from_raw(tx) else {
        return failure(StorkvStatus::Transaction, "transaction handle is closed");
    };
    let Some(scope_handle) = scope_from_raw(scope) else {
        return failure(StorkvStatus::NullPointer, "scope handle is null");
    };
    let result = tx_handle.with_transaction(|transaction| match ttl {
        Some(ttl) => exec(
            &tx_handle.runtime,
            transaction.put_with_ttl(&scope_handle.scope, key, value, ttl),
        ),
        None => exec(
            &tx_handle.runtime,
            transaction.put(&scope_handle.scope, key, value),
        ),
    });
    match result {
        Some(Ok(())) => {
            clear_error();
            StorkvStatus::Ok
        }
        Some(Err(error)) => fail_with(&error),
        None => failure(StorkvStatus::Transaction, "transaction is finished"),
    }
}

/// Buffer a delete inside a transaction.
///
/// # Safety
///
/// Both handles must be live and `key` must reference readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_delete(
    tx: *mut StorkvTxHandle,
    scope: *mut StorkvScopeHandle,
    key: StorkvSlice,
) -> StorkvStatus {
    guard_status(|| {
        if tx.is_null() || scope.is_null() {
            return failure(StorkvStatus::NullPointer, "handle is null");
        }
        // SAFETY: The caller guarantees that the key references readable bytes.
        let key = match unsafe { key.try_as_bytes() } {
            Ok(key) => key,
            Err(status) => return failure(status, "key slice is invalid"),
        };
        let Some(tx_handle) = tx_from_raw(tx) else {
            return failure(StorkvStatus::Transaction, "transaction handle is closed");
        };
        let Some(scope_handle) = scope_from_raw(scope) else {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        };
        let result = tx_handle.with_transaction(|transaction| {
            exec(
                &tx_handle.runtime,
                transaction.delete(&scope_handle.scope, key),
            )
        });
        match result {
            Some(Ok(())) => {
                clear_error();
                StorkvStatus::Ok
            }
            Some(Err(error)) => fail_with(&error),
            None => failure(StorkvStatus::Transaction, "transaction is finished"),
        }
    })
}

/// Roll back a transaction and release its handle.
///
/// # Safety
///
/// `tx` must come from [`storkv_tx_begin`](crate::transaction::storkv_tx_begin).
/// Do not use it after this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_rollback(tx: *mut StorkvTxHandle) {
    guard_void(|| drop_tx(tx));
}
