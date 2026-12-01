//! Single-scope operations for the C ABI.

pub mod read;
pub mod write;

pub use read::{storkv_exists, storkv_get, storkv_scan_prefix, storkv_scan_range};
pub use write::{storkv_delete, storkv_get_and_touch, storkv_put, storkv_put_with_ttl};

pub mod put_if;
pub use put_if::storkv_put_if;
