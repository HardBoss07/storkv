use std::ffi::CString;
use std::ptr;

use storkv_ffi::{
    StorkvBytes, StorkvPoolHandle, StorkvScopeHandle, StorkvSlice, StorkvStatus, storkv_get,
    storkv_pool_close, storkv_pool_open, storkv_scope_close, storkv_scope_open,
};

use super::support::{TempDir, slice};

#[test]
fn malformed_slices_and_out_pointers_are_rejected() {
    let dir = TempDir::new("slice_bounds");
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

    let buffer = [b'k'; 8];
    let mut value = StorkvBytes::EMPTY;
    let oversized = StorkvSlice {
        data: buffer.as_ptr(),
        len: usize::MAX,
    };
    assert_eq!(
        unsafe { storkv_get(scope, oversized, &raw mut value) },
        StorkvStatus::InvalidArgument,
        "a length above isize::MAX must be rejected"
    );

    let null_with_len = StorkvSlice {
        data: ptr::null(),
        len: 4,
    };
    assert_eq!(
        unsafe { storkv_get(scope, null_with_len, &raw mut value) },
        StorkvStatus::InvalidArgument,
        "a null pointer with a non-zero length must be rejected"
    );

    let mut storage = [0u8; 64];
    #[expect(
        clippy::cast_ptr_alignment,
        reason = "the test checks that a misaligned pointer is rejected"
    )]
    let misaligned_out = unsafe { storage.as_mut_ptr().add(1) }.cast::<StorkvBytes>();
    assert_eq!(
        unsafe { storkv_get(scope, slice(b"k"), misaligned_out) },
        StorkvStatus::NullPointer,
        "a misaligned out pointer must be rejected before dereference"
    );

    unsafe { storkv_scope_close(scope) };
    unsafe { storkv_pool_close(pool) };
}

#[test]
fn null_pointers_are_rejected() {
    let mut value = StorkvBytes::EMPTY;
    assert_eq!(
        unsafe { storkv_get(ptr::null_mut(), slice(b"k"), &raw mut value) },
        StorkvStatus::NullPointer
    );
    let mut pool: *mut StorkvPoolHandle = ptr::null_mut();
    assert_eq!(
        unsafe { storkv_pool_open(ptr::null(), ptr::null(), &raw mut pool) },
        StorkvStatus::NullPointer
    );
    assert!(pool.is_null());
}
