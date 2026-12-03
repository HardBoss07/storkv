//! `storkvd` daemon entry point.

use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    storkv_server::run_cli().await
}
