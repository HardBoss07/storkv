//! Command line arguments for `storkv-top`.

use clap::Parser;

/// Command line arguments for the terminal dashboard.
#[derive(Parser, Debug)]
#[command(
    name = "storkv-top",
    version,
    about = "Live StorKV diagnostics dashboard"
)]
pub struct TopArgs {
    /// Polling interval in milliseconds.
    #[arg(long, default_value_t = 1000)]
    pub interval_ms: u64,
    /// Native address of the storkvd node (host:port or URI).
    #[arg(long, default_value = "127.0.0.1:7878")]
    pub sock: String,
    /// Shared admin token for the native connection.
    #[arg(long, env = "STORKV_ADMIN_TOKEN")]
    pub admin_token: Option<String>,
}
