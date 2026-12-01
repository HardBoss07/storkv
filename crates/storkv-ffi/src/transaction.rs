//! Explicit transaction entry points for the C ABI.

use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use storkv_sdk::{SdkError, StorkvPool, Transaction};

use crate::error::{clear_error, fail_with, failure, guard_status};
use crate::handles::{
    TxHandle, TxSource, allocate, dispose, drop_tx, exec, pool_from_raw, tx_into_raw,
};
use crate::types::{
    StorkvPoolHandle, StorkvRetryConfig, StorkvStatus, StorkvTxCallback, StorkvTxHandle,
};

pub mod read;
pub mod write;

pub use read::storkv_tx_get;
pub use write::{storkv_tx_delete, storkv_tx_put, storkv_tx_put_with_ttl, storkv_tx_rollback};

#[derive(Clone, Copy)]
struct UserPointer(*mut c_void);

// SAFETY: The pointer is passed through to the caller-supplied callback. The
// callback contract makes the caller responsible for synchronisation.
unsafe impl Send for UserPointer {}
// SAFETY: See the `Send` implementation above.
unsafe impl Sync for UserPointer {}

/// Begin an explicit transaction on a pooled connection.
///
/// # Safety
///
/// `pool` must be a live pool handle and `out` must point to writable storage
/// for one transaction handle pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_begin(
    pool: *mut StorkvPoolHandle,
    out: *mut *mut StorkvTxHandle,
) -> StorkvStatus {
    guard_status(|| {
        if out.is_null() || !out.is_aligned() {
            return failure(
                StorkvStatus::NullPointer,
                "out transaction handle is invalid",
            );
        }
        // SAFETY: `out` is non-null, aligned, and writable (checked above).
        unsafe { *out = std::ptr::null_mut() };
        let Some(handle) = pool_from_raw(pool) else {
            return failure(StorkvStatus::NullPointer, "pool handle is null");
        };
        let connection = match exec(&handle.runtime, handle.pool.acquire()) {
            Ok(connection) => connection,
            Err(error) => return fail_with(&error),
        };
        let transaction = match exec(&handle.runtime, connection.begin()) {
            Ok(transaction) => transaction,
            Err(error) => return fail_with(&error),
        };
        clear_error();
        // SAFETY: `out` is non-null, aligned, and writable (checked above).
        unsafe {
            *out = tx_into_raw(TxHandle {
                runtime: handle.runtime.clone(),
                source: Mutex::new(TxSource::Owned(Some(Box::new(transaction)))),
            });
        };
        StorkvStatus::Ok
    })
}

/// Run a callback inside a transaction with automatic OCC retries.
///
/// The callback must call [`storkv_tx_get`],
/// [`storkv_tx_put`], and
/// [`storkv_tx_delete`] on the handle it
/// receives. It must not commit or roll back. The helper commits when the
/// callback returns [`StorkvStatus::Ok`] and rolls back otherwise.
///
/// # Safety
///
/// `pool` must be a live pool handle, `callback` must be a valid function
/// pointer, and the helper passes `user` through unchanged.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_run(
    pool: *mut StorkvPoolHandle,
    config: *const StorkvRetryConfig,
    callback: StorkvTxCallback,
    user: *mut c_void,
    out_committed: *mut i32,
) -> StorkvStatus {
    guard_status(|| {
        if out_committed.is_null() || !out_committed.is_aligned() {
            return failure(StorkvStatus::NullPointer, "out_committed is invalid");
        }
        // SAFETY: `out_committed` is non-null, aligned, and writable.
        unsafe { *out_committed = 0 };
        let Some(callback) = callback else {
            return failure(StorkvStatus::NullPointer, "callback is null");
        };
        let Some(handle) = pool_from_raw(pool) else {
            return failure(StorkvStatus::NullPointer, "pool handle is null");
        };
        let config = if config.is_null() {
            StorkvRetryConfig::default()
        } else if !config.is_aligned() {
            return failure(StorkvStatus::InvalidArgument, "config is misaligned");
        } else {
            // SAFETY: The caller guarantees a readable config value.
            unsafe { *config }
        };
        let pool_ref: StorkvPool = handle.pool.clone();
        let runtime = handle.runtime.clone();
        let reported = Arc::new(AtomicI32::new(StorkvStatus::Ok as i32));
        let reported_in = reported.clone();
        let user = UserPointer(user);
        let runtime_in = runtime.clone();
        let outcome = exec(
            &runtime,
            pool_ref.transaction_with(config.to_policy(), move |transaction| {
                let reported = reported_in.clone();
                let runtime = runtime_in.clone();
                let user = user;
                // SAFETY: `callback` is a valid function pointer and the
                // handle stays live for the call.
                let status = {
                    let callback_handle = allocate(TxHandle {
                        runtime,
                        source: Mutex::new(TxSource::Borrowed(std::ptr::from_mut::<Transaction>(
                            transaction,
                        ))),
                    });
                    // SAFETY: `callback` is a valid function pointer and the
                    // handle stays live for the call.
                    let status = unsafe { callback(callback_handle.cast(), user.0) };
                    dispose(callback_handle);
                    status
                };
                reported.store(status as i32, Ordering::SeqCst);
                let outcome = if status == StorkvStatus::Ok {
                    Ok(())
                } else {
                    Err(SdkError::Unsupported(
                        "transaction callback reported failure".into(),
                    ))
                };
                Box::pin(std::future::ready(outcome))
            }),
        );
        match outcome {
            Ok(()) => {
                clear_error();
                // SAFETY: `out_committed` is non-null, aligned, and writable.
                unsafe { *out_committed = 1 };
                StorkvStatus::Ok
            }
            Err(error) => {
                let reported = reported.load(Ordering::SeqCst);
                if reported == StorkvStatus::Ok as i32 {
                    fail_with(&error)
                } else {
                    failure(status_from_code(reported), "transaction callback failed")
                }
            }
        }
    })
}

const fn status_from_code(code: i32) -> StorkvStatus {
    match code {
        0 => StorkvStatus::Ok,
        1 => StorkvStatus::NullPointer,
        2 => StorkvStatus::InvalidArgument,
        3 => StorkvStatus::Pool,
        4 => StorkvStatus::Scope,
        5 => StorkvStatus::Transaction,
        6 => StorkvStatus::Serialization,
        7 => StorkvStatus::Watch,
        8 => StorkvStatus::Timeout,
        _ => StorkvStatus::Internal,
    }
}

/// Commit a transaction and release its handle.
///
/// # Safety
///
/// `tx` must come from [`storkv_tx_begin`]. Do not use it after this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn storkv_tx_commit(tx: *mut StorkvTxHandle) -> StorkvStatus {
    guard_status(|| {
        if tx.is_null() {
            return failure(StorkvStatus::NullPointer, "transaction handle is null");
        }
        let Some(handle) = crate::handles::tx_from_raw(tx) else {
            return failure(StorkvStatus::Transaction, "transaction handle is closed");
        };
        let runtime = handle.runtime.clone();
        let transaction = match handle.take_owned() {
            Ok(transaction) => transaction,
            Err(StorkvStatus::InvalidArgument) => {
                drop(handle);
                drop_tx(tx);
                return failure(
                    StorkvStatus::InvalidArgument,
                    "a callback transaction is committed by the retry helper",
                );
            }
            Err(_) => {
                drop(handle);
                drop_tx(tx);
                return failure(StorkvStatus::Transaction, "transaction is finished");
            }
        };
        drop(handle);
        drop_tx(tx);
        match exec(&runtime, transaction.commit()) {
            Ok(()) => {
                clear_error();
                StorkvStatus::Ok
            }
            Err(error) => fail_with(&error),
        }
    })
}
