//! Opaque handle allocation, lifecycle, and ownership helpers for the C ABI.
//!
//! Each opaque handle points to an internal cell that owns an `Arc` of the real
//! handle state. An FFI call clones the `Arc` before it runs. A close call
//! takes the `Arc` out of the cell. The cell itself stays allocated, so a
//! concurrent call never reads freed memory. The `Arc` drops when the last
//! active call finishes.

use std::future::Future;
use std::sync::{Arc, Mutex};

use storkv_sdk::{Scope, StorkvPool, Transaction, WatchStream};
use tokio::runtime::Runtime;

use crate::types::{StorkvPoolHandle, StorkvScopeHandle, StorkvTxHandle, StorkvWatchHandle};

pub(crate) struct PoolHandle {
    pub(crate) runtime: Arc<Runtime>,
    pub(crate) pool: StorkvPool,
}

pub(crate) struct ScopeHandle {
    pub(crate) runtime: Arc<Runtime>,
    pub(crate) scope: Scope,
}

pub(crate) struct WatchHandle {
    pub(crate) runtime: Arc<Runtime>,
    pub(crate) stream: tokio::sync::Mutex<WatchStream>,
    pub(crate) cancel: tokio::sync::Notify,
}

/// Owner of the transaction behind an FFI transaction handle.
pub(crate) enum TxSource {
    /// The FFI layer owns the boxed transaction.
    Owned(Option<Box<Transaction>>),
    /// A callback borrows a transaction owned by the retry helper.
    Borrowed(*mut Transaction),
}

pub(crate) struct TxHandle {
    pub(crate) runtime: Arc<Runtime>,
    pub(crate) source: Mutex<TxSource>,
}

#[expect(
    clippy::non_send_fields_in_send_ty,
    reason = "the mutex serialises the borrowed transaction pointer"
)]
// SAFETY: `Mutex` serialises access to the `TxSource`. The only raw pointer in
// `TxSource` points to a transaction that the retry helper owns for the whole
// duration of the callback.
unsafe impl Send for TxHandle {}
// SAFETY: See the `Send` implementation above. All mutation goes through the
// mutex, so shared access is safe.
unsafe impl Sync for TxHandle {}

impl TxHandle {
    /// Run `body` with exclusive access to the transaction.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mutex guard must stay locked while `body` runs"
    )]
    pub(crate) fn with_transaction<R>(
        &self,
        body: impl FnOnce(&mut Transaction) -> R,
    ) -> Option<R> {
        let mut guard = lock(&self.source);
        match &mut *guard {
            TxSource::Owned(slot) => slot.as_deref_mut().map(body),
            TxSource::Borrowed(pointer) => {
                let pointer = *pointer;
                if pointer.is_null() || !pointer.is_aligned() {
                    return None;
                }
                // SAFETY: The retry helper owns the transaction for the whole
                // callback. The mutex serialises all access to it.
                Some(body(unsafe { &mut *pointer }))
            }
        }
    }

    /// Take the boxed transaction out of the handle.
    ///
    /// # Errors
    ///
    /// Returns [`StorkvStatus::InvalidArgument`] for a callback transaction.
    /// Returns [`StorkvStatus::Transaction`] when the transaction is already
    /// finished.
    pub(crate) fn take_owned(&self) -> Result<Box<Transaction>, crate::types::StorkvStatus> {
        let mut guard = lock(&self.source);
        match &mut *guard {
            TxSource::Owned(slot) => slot.take().ok_or(crate::types::StorkvStatus::Transaction),
            TxSource::Borrowed(_) => Err(crate::types::StorkvStatus::InvalidArgument),
        }
    }
}

/// Lock a mutex and recover the guard when the lock shows poisoning.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Slot that keeps one handle state alive until close and all calls finish.
struct HandleCell<T> {
    slot: Mutex<Option<Arc<T>>>,
}

impl<T> HandleCell<T> {
    fn new(inner: T) -> Self {
        Self {
            slot: Mutex::new(Some(Arc::new(inner))),
        }
    }

    fn acquire(&self) -> Option<Arc<T>> {
        lock(&self.slot).as_ref().map(Arc::clone)
    }

    fn take(&self) -> Option<Arc<T>> {
        lock(&self.slot).take()
    }
}

fn cell_of<T>(pointer: *mut T) -> Option<*mut HandleCell<T>> {
    if pointer.is_null() || !(pointer as usize).is_multiple_of(align_of::<HandleCell<T>>()) {
        return None;
    }
    Some(pointer.cast::<HandleCell<T>>())
}

pub(crate) fn acquire<T>(pointer: *mut T) -> Option<Arc<T>> {
    let cell = cell_of(pointer)?;
    // SAFETY: The cell stays allocated until the process exits. The caller
    // supplies a pointer from a matching `allocate` call.
    unsafe { (*cell).acquire() }
}

pub(crate) fn release<T>(pointer: *mut T) -> Option<Arc<T>> {
    let cell = cell_of(pointer)?;
    // SAFETY: The cell stays allocated until the process exits. The caller
    // supplies a pointer from a matching `allocate` call.
    unsafe { (*cell).take() }
}

pub(crate) fn allocate<T>(inner: T) -> *mut T {
    Box::into_raw(Box::new(HandleCell::new(inner))).cast::<T>()
}

/// Free a cell created for one short-lived call such as [`crate::storkv_tx_run`].
pub(crate) fn dispose<T>(pointer: *mut T) {
    let Some(cell) = cell_of(pointer) else {
        return;
    };
    // SAFETY: The caller guarantees that no other thread uses the pointer.
    drop(unsafe { Box::from_raw(cell) });
}

pub(crate) fn exec<F: Future>(runtime: &Runtime, future: F) -> F::Output {
    if tokio::runtime::Handle::try_current().is_ok() {
        tokio::task::block_in_place(|| runtime.block_on(future))
    } else {
        runtime.block_on(future)
    }
}

pub(crate) fn pool_from_raw(pointer: *mut StorkvPoolHandle) -> Option<Arc<PoolHandle>> {
    acquire(pointer.cast::<PoolHandle>())
}

pub(crate) fn scope_from_raw(pointer: *mut StorkvScopeHandle) -> Option<Arc<ScopeHandle>> {
    acquire(pointer.cast::<ScopeHandle>())
}

pub(crate) fn tx_from_raw(pointer: *mut StorkvTxHandle) -> Option<Arc<TxHandle>> {
    acquire(pointer.cast::<TxHandle>())
}

pub(crate) fn watch_from_raw(pointer: *mut StorkvWatchHandle) -> Option<Arc<WatchHandle>> {
    acquire(pointer.cast::<WatchHandle>())
}

pub(crate) fn pool_into_raw(handle: PoolHandle) -> *mut StorkvPoolHandle {
    allocate(handle).cast::<StorkvPoolHandle>()
}

pub(crate) fn scope_into_raw(handle: ScopeHandle) -> *mut StorkvScopeHandle {
    allocate(handle).cast::<StorkvScopeHandle>()
}

pub(crate) fn tx_into_raw(handle: TxHandle) -> *mut StorkvTxHandle {
    allocate(handle).cast::<StorkvTxHandle>()
}

pub(crate) fn watch_into_raw(handle: WatchHandle) -> *mut StorkvWatchHandle {
    allocate(handle).cast::<StorkvWatchHandle>()
}

pub(crate) fn drop_pool(pointer: *mut StorkvPoolHandle) {
    drop(release(pointer.cast::<PoolHandle>()));
}

pub(crate) fn drop_scope(pointer: *mut StorkvScopeHandle) {
    drop(release(pointer.cast::<ScopeHandle>()));
}

pub(crate) fn drop_tx(pointer: *mut StorkvTxHandle) {
    drop(release(pointer.cast::<TxHandle>()));
}

pub(crate) fn drop_watch(pointer: *mut StorkvWatchHandle) {
    if let Some(handle) = release(pointer.cast::<WatchHandle>()) {
        handle.cancel.notify_waiters();
    }
}

pub(crate) fn build_runtime() -> std::io::Result<Arc<Runtime>> {
    Ok(Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("storkv-ffi")
            .build()?,
    ))
}
