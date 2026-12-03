//! `storkvctl` operator CLI entry point.

use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    storkv_cli::run_cli().await
}
