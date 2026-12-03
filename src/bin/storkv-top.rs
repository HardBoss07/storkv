//! `storkv-top` binary installed by the `storkv` umbrella crate.

use std::io;

#[tokio::main]
async fn main() -> io::Result<()> {
    storkv_tui::run_cli().await
}
