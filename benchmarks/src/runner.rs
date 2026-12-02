//! Closed-loop and open-loop execution.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::cli::Args;
use crate::error::{BenchError, Result};
use crate::generator::KeyGenerator;
use crate::histogram::Histogram;
use crate::payload::PayloadProfile;
use crate::report::{Report, Sample};
use crate::rng::Rng;
use crate::workload::{Operation, Workload};

mod stats;

use stats::{dir_size, rss_kib};

/// A storage engine that a benchmark worker can call.
pub trait Engine: Send + Sync {
    /// Read one key.
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>>;
    /// Write one key.
    fn put(&self, key: &[u8], value: &[u8]) -> Result<()>;
    /// Scan a key range and return the number of entries.
    fn scan(&self, start: &[u8], end: &[u8]) -> Result<usize>;
}

struct Reading {
    at: Duration,
    latency_us: u64,
    bytes: u64,
}

/// Return the scheduled offset of one open-loop operation.
pub fn scheduled_offset(index: u64, rate: u64) -> Duration {
    Duration::from_nanos(index.saturating_mul(1_000_000_000) / rate.max(1))
}

/// Run one benchmark and return the report.
///
/// # Errors
///
/// Returns an error when a worker fails or a report cannot be encoded.
pub fn run(args: &Args, engine: &Arc<dyn Engine>, data_dir: Option<&Path>) -> Result<Report> {
    let warmup = Duration::from_secs(args.warmup_secs());
    let measure = Duration::from_secs(args.measure_secs());
    let total = warmup.saturating_add(measure);
    let start = Instant::now();
    let shared = Arc::new(args.clone());
    let mut handles = Vec::with_capacity(args.threads);
    for worker in 0..args.threads {
        let worker_args = Arc::clone(&shared);
        let worker_engine = Arc::clone(engine);
        handles.push(std::thread::spawn(move || {
            worker_loop(&worker_args, &*worker_engine, worker, start, total)
        }));
    }
    let mut readings = Vec::new();
    for handle in handles {
        let result = handle
            .join()
            .map_err(|_| BenchError::Invalid("worker thread panicked".into()))?;
        readings.extend(result?);
    }

    let mut buckets: BTreeMap<u64, Vec<(u64, u64)>> = BTreeMap::new();
    for reading in readings {
        let second = reading.at.as_secs();
        if second >= warmup.as_secs() && second < warmup.as_secs() + measure.as_secs() {
            buckets
                .entry(second - warmup.as_secs())
                .or_default()
                .push((reading.latency_us, reading.bytes));
        }
    }

    let logical_bytes: u64 = buckets.values().flatten().map(|(_, bytes)| *bytes).sum();
    let directory_bytes = data_dir.map_or(0, dir_size);
    let amplification = if logical_bytes > 0 && directory_bytes > 0 {
        (directory_bytes.saturating_mul(100) / logical_bytes).max(100)
    } else {
        100
    };

    let mut samples = Vec::with_capacity(buckets.len());
    let mut latencies = Vec::new();
    let mut total_ops = 0u64;
    let mut total_bytes = 0u64;
    for (second, readings) in buckets {
        let bytes: u64 = readings.iter().map(|(_, bytes)| *bytes).sum();
        let latency: Vec<u64> = readings.iter().map(|(latency, _)| *latency).collect();
        let histogram = Histogram::from_samples(latency.clone());
        total_ops += histogram.len() as u64;
        total_bytes += bytes;
        latencies.extend(latency);
        samples.push(Sample {
            second,
            ops_per_sec: histogram.len() as u64,
            mib_per_sec: bytes / (1024 * 1024),
            p50_us: histogram.percentile(50),
            p99_us: histogram.percentile(99),
            p999_us: histogram.per_mille(999),
            max_us: histogram.max(),
            rss_kib: rss_kib(),
            write_amp_x100: amplification,
            space_amp_x100: amplification,
        });
    }
    let overall = Histogram::from_samples(latencies);
    Ok(Report {
        mode: format!("{:?}", args.mode).to_lowercase(),
        transport: format!("{:?}", args.transport).to_lowercase(),
        workload: format!("{:?}", args.workload).to_lowercase(),
        distribution: format!("{:?}", args.distribution).to_lowercase(),
        profile: format!("{:?}", args.profile).to_lowercase(),
        threads: args.threads,
        rate: args.rate,
        total_ops,
        total_bytes,
        p50_us: overall.percentile(50),
        p99_us: overall.percentile(99),
        p999_us: overall.per_mille(999),
        max_us: overall.max(),
        samples,
    })
}

fn worker_loop(
    args: &Args,
    engine: &dyn Engine,
    worker: usize,
    start: Instant,
    total: Duration,
) -> Result<Vec<Reading>> {
    let seed = 0x51ed_2701_u64.wrapping_add(worker as u64 * 0x9e37_79b9);
    let mut rng = Rng::new(seed);
    let mut keys = KeyGenerator::new(args.distribution, args.keys, seed ^ 0xa5a5);
    let payload = PayloadProfile {
        key_size: args.key_size,
        value_size: args.value_size,
        entropy: args.entropy,
    };
    let workload = Workload::new(args.workload);
    let offset = (worker as u64).saturating_mul(args.operations) / args.threads as u64;
    let mut readings = Vec::new();
    let mut sequence = 0u64;
    loop {
        let index = sequence.saturating_add(offset);
        let at = if let Some(rate) = args.rate {
            let scheduled = scheduled_offset(index, rate);
            if scheduled >= total {
                break;
            }
            let target = start + scheduled;
            let now = Instant::now();
            if target > now {
                std::thread::sleep(target - now);
            }
            start.elapsed()
        } else {
            let at = start.elapsed();
            if at >= total {
                break;
            }
            at
        };
        let began = Instant::now();
        let bytes = execute(
            engine,
            workload.operation(index),
            &mut keys,
            &payload,
            &mut rng,
            index,
        )?;
        readings.push(Reading {
            at,
            latency_us: began.elapsed().as_micros() as u64,
            bytes,
        });
        sequence = sequence.saturating_add(args.threads as u64);
    }
    Ok(readings)
}

fn execute(
    engine: &dyn Engine,
    operation: Operation,
    keys: &mut KeyGenerator,
    payload: &PayloadProfile,
    rng: &mut Rng,
    sequence: u64,
) -> Result<u64> {
    let key_index = keys.next_index(sequence);
    let key = payload.key(key_index);
    match operation {
        Operation::Read => {
            engine.get(&key)?;
            Ok(key.len() as u64)
        }
        Operation::Insert | Operation::Update => {
            let value = payload.value(rng);
            engine.put(&key, &value)?;
            Ok((key.len() + value.len()) as u64)
        }
        Operation::Scan => {
            let end = payload.key(key_index.saturating_add(100));
            engine.scan(&key, &end)?;
            Ok((key.len() + end.len()) as u64)
        }
        Operation::ReadModifyWrite => {
            engine.get(&key)?;
            let value = payload.value(rng);
            engine.put(&key, &value)?;
            Ok((key.len() + value.len()) as u64)
        }
    }
}
