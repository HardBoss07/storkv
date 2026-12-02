//! Run the benchmark harness and print the system specifications.

use std::path::{Path, PathBuf};

use crate::error::{Result, XtaskError};

pub mod sysinfo;

const DEFAULT_DURATION_SECS: u64 = 5;
const DEFAULT_WORKLOAD: &str = "w-a";
const DEFAULT_DISTRIBUTION: &str = "zipf";
const DEFAULT_THREADS: usize = 4;
const DEFAULT_KEYS: u64 = 50_000;
const WARMUP_SECS: u64 = 2;

/// Benchmark execution mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchMode {
    /// Run the engine inside the harness process.
    Embedded,
    /// Run against a network server.
    Server,
}

/// Options for the `bench` command.
pub struct BenchOptions {
    /// Measurement window in seconds.
    pub duration_secs: u64,
    /// YCSB workload name.
    pub workload: String,
    /// Key distribution name.
    pub distribution: String,
    /// Worker count.
    pub threads: usize,
    /// Execution mode.
    pub mode: BenchMode,
    /// Server listener for server mode.
    pub target: Option<String>,
    /// JSON report path.
    pub output: Option<String>,
}

/// Parse the `bench` command arguments.
///
/// # Errors
///
/// Returns an error for an unknown option or an out-of-range value.
pub fn parse_options(mut arguments: impl Iterator<Item = String>) -> Result<BenchOptions> {
    let mut options = BenchOptions {
        duration_secs: DEFAULT_DURATION_SECS,
        workload: DEFAULT_WORKLOAD.to_owned(),
        distribution: DEFAULT_DISTRIBUTION.to_owned(),
        threads: default_threads(),
        mode: BenchMode::Embedded,
        target: None,
        output: None,
    };
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--duration-secs" => {
                let value = value(&mut arguments, "--duration-secs")?;
                options.duration_secs = seconds(&value, "--duration-secs")?;
            }
            "--workload" => options.workload = value(&mut arguments, "--workload")?,
            "--distribution" => {
                options.distribution = value(&mut arguments, "--distribution")?;
            }
            "--threads" => {
                let value = value(&mut arguments, "--threads")?;
                options.threads = value.parse::<usize>().map_err(|_| {
                    XtaskError::InvalidArgument(format!(
                        "--threads must be a positive integer, got `{value}`"
                    ))
                })?;
                if options.threads == 0 {
                    return Err(XtaskError::InvalidArgument(
                        "--threads must be greater than zero".into(),
                    ));
                }
            }
            "--mode" => options.mode = mode(&value(&mut arguments, "--mode")?)?,
            "--target" => options.target = Some(value(&mut arguments, "--target")?),
            "--output" => options.output = Some(value(&mut arguments, "--output")?),
            other if other.starts_with("--") => {
                return Err(XtaskError::InvalidArgument(format!(
                    "unknown bench option `{other}`"
                )));
            }
            positional => options.duration_secs = seconds(positional, "SECONDS")?,
        }
    }
    if options.mode == BenchMode::Server && options.target.is_none() {
        return Err(XtaskError::InvalidArgument(
            "--target is required in server mode".into(),
        ));
    }
    Ok(options)
}

/// Print the system specifications and run the benchmark harness.
///
/// # Errors
///
/// Returns an error when the harness cannot start or exits with failure.
pub fn run(root: &Path, options: &BenchOptions) -> Result<()> {
    sysinfo::print();
    let data_dir = match options.mode {
        BenchMode::Embedded => Some(temporary_data_dir()),
        BenchMode::Server => None,
    };
    let result = run_harness(root, options, data_dir.as_deref());
    if let Some(directory) = &data_dir {
        let _ = std::fs::remove_dir_all(directory);
    }
    result
}

fn run_harness(root: &Path, options: &BenchOptions, data_dir: Option<&Path>) -> Result<()> {
    let arguments = harness_args(options, data_dir);
    let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
    crate::test_runner::cargo(root, &borrowed, "cargo run storkv-benchmarks")
}

fn harness_args(options: &BenchOptions, data_dir: Option<&Path>) -> Vec<String> {
    let mode = match options.mode {
        BenchMode::Embedded => "embedded",
        BenchMode::Server => "server",
    };
    let mut arguments = vec![
        "run".to_owned(),
        "--release".to_owned(),
        "-p".to_owned(),
        "storkv-benchmarks".to_owned(),
        "--".to_owned(),
        "--mode".to_owned(),
        mode.to_owned(),
        "--workload".to_owned(),
        options.workload.clone(),
        "--distribution".to_owned(),
        options.distribution.clone(),
        "--threads".to_owned(),
        options.threads.to_string(),
        "--keys".to_owned(),
        DEFAULT_KEYS.to_string(),
        "--warmup-secs".to_owned(),
        WARMUP_SECS.to_string(),
        "--measure-secs".to_owned(),
        options.duration_secs.to_string(),
    ];
    if let Some(target) = &options.target {
        arguments.push("--target".to_owned());
        arguments.push(target.clone());
    }
    if let Some(output) = &options.output {
        arguments.push("--output".to_owned());
        arguments.push(output.clone());
    }
    if let Some(directory) = data_dir {
        arguments.push("--data-dir".to_owned());
        arguments.push(directory.display().to_string());
    }
    arguments
}

fn temporary_data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("storkv-xtask-bench-{}", std::process::id()))
}

fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(DEFAULT_THREADS, std::num::NonZero::get)
}

fn value(arguments: &mut impl Iterator<Item = String>, option: &str) -> Result<String> {
    let value = arguments
        .next()
        .ok_or_else(|| XtaskError::InvalidArgument(format!("{option} requires a value")))?;
    if value.trim().is_empty() {
        return Err(XtaskError::InvalidArgument(format!("{option} is empty")));
    }
    Ok(value)
}

fn seconds(raw: &str, label: &str) -> Result<u64> {
    let seconds = raw.parse::<u64>().map_err(|_| {
        XtaskError::InvalidArgument(format!("{label} must be a positive integer, got `{raw}`"))
    })?;
    if seconds == 0 {
        return Err(XtaskError::InvalidArgument(format!(
            "{label} must be greater than zero"
        )));
    }
    Ok(seconds)
}

fn mode(raw: &str) -> Result<BenchMode> {
    match raw {
        "embedded" => Ok(BenchMode::Embedded),
        "server" => Ok(BenchMode::Server),
        other => Err(XtaskError::InvalidArgument(format!(
            "unknown bench mode `{other}`"
        ))),
    }
}
