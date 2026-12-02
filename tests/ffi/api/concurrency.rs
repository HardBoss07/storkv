use std::ffi::CString;
use std::ptr;

use storkv_ffi::{
    StorkvPoolHandle, StorkvScopeHandle, StorkvStatus, StorkvWatchEvent, StorkvWatchHandle,
    storkv_pool_close, storkv_pool_open, storkv_scope_close, storkv_scope_open, storkv_watch_close,
    storkv_watch_next, storkv_watch_prefix,
};

use super::support::{TempDir, slice};

#[test]
fn watch_close_is_safe_while_next_blocks() {
    let dir = TempDir::new("watch_close_race");
    let uri = CString::new(format!("file://{}", dir.path.display())).unwrap();
    let mut pool: *mut StorkvPoolHandle = ptr::null_mut();
    assert_eq!(
        unsafe { storkv_pool_open(uri.as_ptr(), ptr::null(), &raw mut pool) },
        StorkvStatus::Ok
    );
    let name = CString::new("default").unwrap();
    let mut scope: *mut StorkvScopeHandle = ptr::null_mut();
    assert_eq!(
        unsafe { storkv_scope_open(pool, name.as_ptr(), &raw mut scope) },
        StorkvStatus::Ok
    );
    let mut watch: *mut StorkvWatchHandle = ptr::null_mut();
    assert_eq!(
        unsafe { storkv_watch_prefix(scope, slice(b"race:"), &raw mut watch) },
        StorkvStatus::Ok
    );

    let watch_address = watch as usize;
    let (started, started_rx) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        started.send(()).expect("signal start");
        let mut event = std::mem::MaybeUninit::<StorkvWatchEvent>::uninit();
        unsafe {
            storkv_watch_next(
                watch_address as *mut StorkvWatchHandle,
                event.as_mut_ptr(),
                5_000,
            )
        }
    });

    started_rx.recv().expect("reader started");
    std::thread::sleep(std::time::Duration::from_millis(100));
    unsafe { storkv_watch_close(watch) };

    let status = reader.join().expect("reader thread must not abort");
    assert_ne!(
        status,
        StorkvStatus::Ok,
        "a closed watch must not return an event"
    );

    unsafe { storkv_scope_close(scope) };
    unsafe { storkv_pool_close(pool) };
}
