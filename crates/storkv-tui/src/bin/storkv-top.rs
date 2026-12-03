//! `storkv-top` terminal dashboard entry point.

use std::io;

#[tokio::main]
async fn main() -> io::Result<()> {
    storkv_tui::run_cli().await
}
