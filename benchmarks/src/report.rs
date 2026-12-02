//! JSON and Markdown report output.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::error::{BenchError, Result};

/// One 1-second telemetry interval.
#[derive(Debug, Clone, Serialize)]
pub struct Sample {
    /// Interval number, starting at zero for the measurement window.
    pub second: u64,
    /// Completed operations in the interval.
    pub ops_per_sec: u64,
    /// Transferred mebibytes per second.
    pub mib_per_sec: u64,
    /// Median latency in microseconds.
    pub p50_us: u64,
    /// 99th percentile latency in microseconds.
    pub p99_us: u64,
    /// 99.9th percentile latency in microseconds.
    pub p999_us: u64,
    /// Maximum latency in microseconds.
    pub max_us: u64,
    /// Resident set size in kibibytes.
    pub rss_kib: u64,
    /// Write amplification in hundredths.
    pub write_amp_x100: u64,
    /// Space amplification in hundredths.
    pub space_amp_x100: u64,
}

/// Run summary and time-series samples.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Mode name.
    pub mode: String,
    /// Transport name.
    pub transport: String,
    /// Workload name.
    pub workload: String,
    /// Distribution name.
    pub distribution: String,
    /// Duration profile name.
    pub profile: String,
    /// Worker count.
    pub threads: usize,
    /// Open-loop rate, when set.
    pub rate: Option<u64>,
    /// Total measured operations.
    pub total_ops: u64,
    /// Total measured bytes.
    pub total_bytes: u64,
    /// Overall median latency in microseconds.
    pub p50_us: u64,
    /// Overall 99th percentile latency in microseconds.
    pub p99_us: u64,
    /// Overall 99.9th percentile latency in microseconds.
    pub p999_us: u64,
    /// Overall maximum latency in microseconds.
    pub max_us: u64,
    /// One sample per measurement second.
    pub samples: Vec<Sample>,
}

impl Report {
    /// Write the JSON document and the Markdown table.
    ///
    /// # Errors
    ///
    /// Returns [`BenchError::Report`] when the output file cannot be written.
    pub fn write(&self, output: Option<&Path>) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        println!("{json}");
        println!();
        println!("{}", self.markdown());
        if let Some(path) = output {
            std::fs::write(path, json).map_err(|source| BenchError::Report {
                path: path.to_path_buf(),
                source,
            })?;
        }
        Ok(())
    }

    /// Render the summary as a Markdown table.
    pub fn markdown(&self) -> String {
        let mut text = String::from(
            "| second | ops/sec | MiB/s | p50 us | p99 us | p99.9 us | max us | RSS KiB |\n",
        );
        text.push_str("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
        for sample in &self.samples {
            let _ = writeln!(
                text,
                "| {} | {} | {} | {} | {} | {} | {} | {} |",
                sample.second,
                sample.ops_per_sec,
                sample.mib_per_sec,
                sample.p50_us,
                sample.p99_us,
                sample.p999_us,
                sample.max_us,
                sample.rss_kib,
            );
        }
        let _ = write!(
            text,
            "\nMode: {} / {} / {} / {} / {}\n\n",
            self.mode, self.transport, self.workload, self.distribution, self.profile
        );
        let _ = writeln!(
            text,
            "Total: {} ops, {} bytes, p50 {} us, p99 {} us, p99.9 {} us, max {} us",
            self.total_ops, self.total_bytes, self.p50_us, self.p99_us, self.p999_us, self.max_us
        );
        text
    }
}
