//! Unix-domain socket address helpers.
//!
//! Detection is a heuristic. It does not resolve the address or touch the
//! filesystem.

/// Heuristic shared by server/client tooling: an address refers to a
/// Unix-domain socket when it uses the `unix:` scheme or looks like a
/// filesystem path rather than a `host:port` TCP endpoint.
pub fn is_unix_socket_addr(address: &str) -> bool {
    address.starts_with("unix:")
        || address.contains('/')
        || address.as_bytes().ends_with(b".sock")
        || address.contains('\\')
}

/// Strip an optional `unix:` scheme from a socket path.
pub fn unix_socket_path(address: &str) -> &str {
    address.strip_prefix("unix:").unwrap_or(address)
}
