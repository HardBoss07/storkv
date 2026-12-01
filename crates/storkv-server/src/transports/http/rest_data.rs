//! REST data-plane handlers: keys, scans, merges, and transactions.

pub mod key;
pub mod meta;
pub mod scan;
pub mod support;
pub mod tx;

pub(super) use key::{delete_key, get_key, merge, put_key};
pub(super) use meta::{get_and_touch, key_meta, put_if};
pub(super) use scan::{delete_range, scan};
pub(super) use tx::{tx_begin, tx_commit};
