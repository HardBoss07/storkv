//! Networked client operations for a checked-out connection.

mod data;
mod scope;

pub(super) use data::{
    delete, get, get_with_meta, key_meta, merge, put, put_if, put_with_ttl,
    scan_prefix_with_options, scan_range_with_options, set_consistency,
};
pub(super) use scope::{provision, resolve_scope};
