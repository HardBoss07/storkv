//! Reproducible embedded and networked benchmark harness for `StorKV`.
//!
//! The harness supports the YCSB core workloads, several key distributions,
//! closed-loop and open-loop pacing, 1-second telemetry, and a Docker tier
//! orchestrator.

#![warn(missing_docs)]

pub mod cli;
pub mod embedded;
pub mod error;
pub mod generator;
pub mod histogram;
pub mod orchestrator;
pub mod payload;
pub mod report;
pub mod rng;
pub mod runner;
pub mod server;
pub mod workload;

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Parser;

pub use cli::Args;
pub use error::{BenchError, Result};
pub use workload::Workload;

use cli::Mode;
use embedded::EmbeddedEngine;
use runner::Engine;

/// Parse the arguments, run the selected action, and write the report.
///
/// # Errors
///
/// Returns [`BenchError`] for invalid arguments, engine failures, or an
/// unwritable report path.
pub fn run<I>(arguments: I) -> Result<()>
where
    I: IntoIterator<Item = String>,
{
    let args =
        Args::try_parse_from(std::iter::once("storkv-benchmarks".to_owned()).chain(arguments))?;
    args.validate()?;
    if args.tier.is_some() || args.purge || args.chaos {
        return orchestrator::run(&args);
    }
    let (engine, data_dir): (Arc<dyn Engine>, Option<std::path::PathBuf>) = match args.mode {
        Mode::Embedded => {
            let directory = args.data_dir.clone().unwrap_or_else(default_directory);
            std::fs::create_dir_all(&directory)?;
            let engine = EmbeddedEngine::open(&directory)?;
            (Arc::new(engine), Some(directory))
        }
        Mode::Server => (server::engine(&args)?, None),
    };
    let report = runner::run(&args, &engine, data_dir.as_deref())?;
    report.write(args.output.as_deref())
}

fn default_directory() -> std::path::PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    std::env::temp_dir().join(format!("storkv-benchmarks-{}-{stamp}", std::process::id()))
}
