//! Transaction read operations for the C ABI.

use crate::error::{clear_error, fail_with, failure, guard_status};
use crate::handles::{exec, scope_from_raw, tx_from_raw};
use crate::types::{StorkvBytes, StorkvScopeHandle, StorkvSlice, StorkvStatus, StorkvTxHandle};

/// Read one key inside a transaction and add it to the read set.
///
/// # Safety
///
/// `tx` must be a live transaction handle, `scope` must be a live scope handle,
/// and `out_value` must point to writable storage for one byte buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_get(
    tx: *mut StorkvTxHandle,
    scope: *mut StorkvScopeHandle,
    key: StorkvSlice,
    out_value: *mut StorkvBytes,
) -> StorkvStatus {
    guard_status(|| {
        if tx.is_null() || scope.is_null() {
            return failure(StorkvStatus::NullPointer, "handle is null");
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
        let Some(tx_handle) = tx_from_raw(tx) else {
            return failure(StorkvStatus::Transaction, "transaction handle is closed");
        };
        let Some(scope_handle) = scope_from_raw(scope) else {
            return failure(StorkvStatus::NullPointer, "scope handle is null");
        };
        let result = tx_handle.with_transaction(|transaction| {
            exec(
                &tx_handle.runtime,
                transaction.get(&scope_handle.scope, key),
            )
        });
        match result {
            Some(Ok(value)) => {
                clear_error();
                // SAFETY: `out_value` is non-null, aligned, and writable.
                unsafe { *out_value = crate::memory::bytes_to_ffi(value) };
                StorkvStatus::Ok
            }
            Some(Err(error)) => fail_with(&error),
            None => failure(StorkvStatus::Transaction, "transaction is finished"),
        }
    })
}
