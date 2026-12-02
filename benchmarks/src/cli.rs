//! Command line model for the benchmark harness.

use std::path::PathBuf;

use clap::{Parser, ValueEnum};

use crate::error::{BenchError, Result};

/// Execution mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    /// Run the engine inside the harness process.
    Embedded,
    /// Run against a network server.
    Server,
}

/// Network transport used in server mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Transport {
    /// Native `StorKV` TCP protocol.
    Native,
    /// HTTP REST and etcd v3 gateway.
    Http,
    /// Redis RESP.
    Redis,
    /// etcd v3 JSON over HTTP.
    Etcd,
}

/// Workload profile from the YCSB core suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum WorkloadKind {
    /// 100 percent insert.
    #[value(name = "w-load")]
    WLoad,
    /// 50 percent read and 50 percent update.
    #[value(name = "w-a")]
    WA,
    /// 95 percent read and 5 percent update.
    #[value(name = "w-b")]
    WB,
    /// 95 percent read and 5 percent insert.
    #[value(name = "w-d")]
    WD,
    /// 95 percent range scan and 5 percent insert.
    #[value(name = "w-e")]
    WE,
    /// 50 percent read and 50 percent read-modify-write.
    #[value(name = "w-f")]
    WF,
}

/// Key access distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Distribution {
    /// Monotonic keys.
    Sequential,
    /// Equal probability over the keyspace.
    Uniform,
    /// 90 percent of operations hit 10 percent of keys.
    Zipf,
    /// Contiguous key ranges.
    Range,
}

/// Value entropy profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Entropy {
    /// Incompressible pseudo random bytes.
    Random,
    /// Compressible JSON text.
    Json,
}

/// Run duration profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Profile {
    /// Short warmup and measurement window.
    Quick,
    /// Five minute warmup and twenty-five minute measurement window.
    Full,
}

/// Emulated cloud infrastructure tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Tier {
    /// 2 vCPU, 4 GB.
    T1,
    /// 4 vCPU, 8 GB.
    T2,
    /// 2 vCPU, 8 GB.
    T3,
    /// 4 vCPU, 16 GB.
    T4,
    /// 2 vCPU, 16 GB.
    T5,
}

impl Tier {
    /// CPU set for the database container.
    pub const fn cpuset(self) -> &'static str {
        match self {
            Self::T1 | Self::T3 | Self::T5 => "0,2",
            Self::T2 | Self::T4 => "0,2,4,6",
        }
    }

    /// Memory limit for the database container.
    pub const fn memory(self) -> &'static str {
        match self {
            Self::T1 => "4g",
            Self::T2 | Self::T3 => "8g",
            Self::T4 | Self::T5 => "16g",
        }
    }
}

/// Parsed benchmark arguments.
#[derive(Debug, Clone, Parser)]
#[command(name = "storkv-benchmarks", about = "StorKV benchmark harness")]
pub struct Args {
    /// Execution mode.
    #[arg(long, value_enum, default_value = "embedded")]
    pub mode: Mode,
    /// Network transport for server mode.
    #[arg(long, value_enum, default_value = "native")]
    pub transport: Transport,
    /// Server address, for example 127.0.0.1:7878.
    #[arg(long)]
    pub target: Option<String>,
    /// Workload profile.
    #[arg(long, value_enum, default_value = "w-load")]
    pub workload: WorkloadKind,
    /// Key access distribution.
    #[arg(long, value_enum, default_value = "sequential")]
    pub distribution: Distribution,
    /// Value entropy profile.
    #[arg(long, value_enum, default_value = "random")]
    pub entropy: Entropy,
    /// Key size in bytes.
    #[arg(long, default_value_t = 16)]
    pub key_size: usize,
    /// Value size in bytes.
    #[arg(long, default_value_t = 128)]
    pub value_size: usize,
    /// Number of distinct keys.
    #[arg(long, default_value_t = 1000)]
    pub keys: u64,
    /// Number of measured operations.
    #[arg(long, default_value_t = 10_000)]
    pub operations: u64,
    /// Concurrent workers.
    #[arg(long, default_value_t = 1)]
    pub threads: usize,
    /// Open-loop arrival rate in operations per second. Omit for closed-loop.
    #[arg(long)]
    pub rate: Option<u64>,
    /// Duration profile.
    #[arg(long, value_enum, default_value = "quick")]
    pub profile: Profile,
    /// Warmup seconds. Overrides the profile.
    #[arg(long)]
    pub warmup_secs: Option<u64>,
    /// Measurement seconds. Overrides the profile.
    #[arg(long)]
    pub measure_secs: Option<u64>,
    /// Embedded data directory.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
    /// Report path. The harness prints a JSON and Markdown summary to stdout.
    #[arg(long)]
    pub output: Option<PathBuf>,
    /// Run the Docker tier orchestrator for one tier.
    #[arg(long, value_enum)]
    pub tier: Option<Tier>,
    /// Target image for the Docker tier orchestrator.
    #[arg(long, default_value = "storkv-showcase:latest")]
    pub docker_image: String,
    /// Purge the benchmark network and volume, then exit.
    #[arg(long)]
    pub purge: bool,
    /// Run the SIGKILL crash-recovery audit, then exit.
    #[arg(long)]
    pub chaos: bool,
}

impl Args {
    /// Validate every numeric and transport value.
    ///
    /// # Errors
    ///
    /// Returns [`BenchError::Invalid`] for a zero value or a missing target.
    pub fn validate(&self) -> Result<()> {
        if self.threads == 0 {
            return Err(BenchError::Invalid("--threads must be at least 1".into()));
        }
        if self.operations == 0 {
            return Err(BenchError::Invalid(
                "--operations must be at least 1".into(),
            ));
        }
        if self.keys == 0 {
            return Err(BenchError::Invalid("--keys must be at least 1".into()));
        }
        if self.key_size == 0 || self.value_size == 0 {
            return Err(BenchError::Invalid(
                "--key-size and --value-size must be at least 1".into(),
            ));
        }
        if self.rate == Some(0) {
            return Err(BenchError::Invalid("--rate must be at least 1".into()));
        }
        if self.mode == Mode::Server && self.target.is_none() {
            return Err(BenchError::Invalid(
                "--target is required in server mode".into(),
            ));
        }
        Ok(())
    }

    /// Warmup duration from the profile or the override.
    pub const fn warmup_secs(&self) -> u64 {
        match self.warmup_secs {
            Some(value) => value,
            None => match self.profile {
                Profile::Quick => 1,
                Profile::Full => 300,
            },
        }
    }

    /// Measurement duration from the profile or the override.
    pub const fn measure_secs(&self) -> u64 {
        match self.measure_secs {
            Some(value) => value,
            None => match self.profile {
                Profile::Quick => 3,
                Profile::Full => 1500,
            },
        }
    }
}
