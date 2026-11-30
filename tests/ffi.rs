#![expect(
    clippy::undocumented_unsafe_blocks,
    reason = "FFI integration tests exercise the C ABI directly"
)]

#[path = "ffi/api.rs"]
mod api;
#[path = "ffi/header.rs"]
mod header;
#[path = "ffi/layout.rs"]
mod layout;
#[path = "ffi/put_if.rs"]
mod put_if;
