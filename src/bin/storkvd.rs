//! `storkvd` binary installed by the `storkv` umbrella crate.

use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    storkv_server::run_cli().await
}
