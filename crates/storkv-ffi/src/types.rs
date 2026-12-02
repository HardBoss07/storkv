//! C ABI type definitions and layout invariants.

use std::ffi::c_void;

pub mod config;
pub mod put_if;

pub use config::{StorkvPoolConfig, StorkvRetryConfig};
pub use put_if::{StorkvPutCondition, StorkvPutConditionKind, StorkvPutIfResult};

/// Status code returned by every FFI function.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorkvStatus {
    /// The operation succeeded.
    Ok = 0,
    /// A required pointer argument was null.
    NullPointer = 1,
    /// The caller supplied a malformed argument.
    InvalidArgument = 2,
    /// The pool cannot open or is closed.
    Pool = 3,
    /// The scope does not resolve.
    Scope = 4,
    /// The transaction cannot start or commit.
    Transaction = 5,
    /// Encoding or decoding a value failed.
    Serialization = 6,
    /// The watch stream failed.
    Watch = 7,
    /// The operation timed out.
    Timeout = 8,
    /// Any other internal failure.
    Internal = 9,
}

/// Kind of change carried by [`StorkvWatchEvent`].
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorkvEventKind {
    /// A key received a new value.
    Put = 0,
    /// A delete event for one key.
    Delete = 1,
    /// A drop event for one scope.
    DropScope = 2,
    /// A key reached its time to live deadline and expired.
    Expired = 3,
}

/// Owned byte buffer allocated by the FFI layer.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct StorkvBytes {
    /// Pointer to the first byte. Null when `len` is zero.
    pub data: *mut u8,
    /// Number of bytes.
    pub len: usize,
}

impl StorkvBytes {
    /// A buffer with no data.
    pub const EMPTY: Self = Self {
        data: std::ptr::null_mut(),
        len: 0,
    };
}

/// Borrowed byte slice passed into the FFI layer.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct StorkvSlice {
    /// Pointer to the first byte. Null means an open range bound.
    pub data: *const u8,
    /// Number of bytes.
    pub len: usize,
}

impl StorkvSlice {
    /// An empty slice.
    pub const EMPTY: Self = Self {
        data: std::ptr::null(),
        len: 0,
    };

    /// Borrow the slice as bytes.
    ///
    /// # Errors
    ///
    /// Returns [`StorkvStatus::InvalidArgument`] when the pointer is null with a
    /// non-zero length, has a misaligned address, or the length exceeds `isize::MAX`.
    ///
    /// # Safety
    ///
    /// The pointer must reference `len` initialised bytes for the lifetime of
    /// the returned slice.
    pub unsafe fn try_as_bytes(&self) -> Result<&[u8], StorkvStatus> {
        if self.len == 0 {
            return Ok(&[]);
        }
        if self.data.is_null() || !self.data.is_aligned() || self.len > isize::MAX as usize {
            return Err(StorkvStatus::InvalidArgument);
        }
        // SAFETY: The caller guarantees that the pointer references `len`
        // initialised bytes.
        Ok(unsafe { std::slice::from_raw_parts(self.data, self.len) })
    }

    /// Borrow an optional range bound as bytes. A null pointer with zero length
    /// is an open bound.
    ///
    /// # Errors
    ///
    /// Returns [`StorkvStatus::InvalidArgument`] when the slice is invalid.
    ///
    /// # Safety
    ///
    /// The pointer must reference `len` initialised bytes for the lifetime of
    /// the returned slice.
    pub unsafe fn try_bound(&self) -> Result<Option<&[u8]>, StorkvStatus> {
        if self.data.is_null() {
            return if self.len == 0 {
                Ok(None)
            } else {
                Err(StorkvStatus::InvalidArgument)
            };
        }
        // SAFETY: Forwarded to the caller.
        unsafe { self.try_as_bytes() }.map(Some)
    }

    /// Borrow the slice as bytes.
    ///
    /// # Safety
    ///
    /// The pointer must reference `len` initialised bytes for the lifetime of
    /// the returned slice.
    pub const unsafe fn as_bytes(&self) -> &[u8] {
        if self.data.is_null() || self.len == 0 {
            return &[];
        }
        // SAFETY: Forwarded to the caller.
        unsafe { std::slice::from_raw_parts(self.data, self.len) }
    }

    /// Return `true` when the slice is null and therefore an open bound.
    #[must_use]
    pub const fn is_null(&self) -> bool {
        self.data.is_null()
    }
}

/// Owned, NUL-terminated string allocated by the FFI layer.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct StorkvString {
    /// Pointer to the first character.
    pub data: *mut std::ffi::c_char,
    /// Number of characters before the terminating NUL.
    pub len: usize,
}

impl StorkvString {
    /// An empty string.
    pub const EMPTY: Self = Self {
        data: std::ptr::null_mut(),
        len: 0,
    };
}

/// One key/value pair returned by a scan.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct StorkvEntry {
    /// Owned key bytes.
    pub key: StorkvBytes,
    /// Owned value bytes.
    pub value: StorkvBytes,
}

/// Owned array of scan entries.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct StorkvEntries {
    /// Pointer to the first entry.
    pub entries: *mut StorkvEntry,
    /// Number of entries.
    pub len: usize,
}

impl StorkvEntries {
    /// An array with no entries.
    pub const EMPTY: Self = Self {
        entries: std::ptr::null_mut(),
        len: 0,
    };
}

/// One change event returned by a watch stream.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct StorkvWatchEvent {
    /// Kind of change.
    pub kind: StorkvEventKind,
    /// Identifier of the scope that changed.
    pub scope_id: u32,
    /// Commit sequence number of the change.
    pub seq: u64,
    /// Owned key bytes.
    pub key: StorkvBytes,
    /// Owned value bytes. Empty for deletes and scope drops.
    pub value: StorkvBytes,
}

/// Callback invoked by the automatic transaction retry helper.
pub type StorkvTxCallback =
    Option<unsafe extern "C" fn(tx: *mut StorkvTxHandle, user: *mut c_void) -> StorkvStatus>;

/// cbindgen:no-export
/// Opaque pool handle.
#[repr(C)]
pub struct StorkvPoolHandle {
    _private: [u8; 0],
}

/// cbindgen:no-export
/// Opaque scope handle.
#[repr(C)]
pub struct StorkvScopeHandle {
    _private: [u8; 0],
}

/// cbindgen:no-export
/// Opaque transaction handle.
#[repr(C)]
pub struct StorkvTxHandle {
    _private: [u8; 0],
}

/// cbindgen:no-export
/// Opaque watch handle.
#[repr(C)]
pub struct StorkvWatchHandle {
    _private: [u8; 0],
}
