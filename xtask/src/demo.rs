//! Live multi-protocol demonstration of the `StorKV` server.

use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::error::{Result, XtaskError};
use crate::test_runner;
use crate::tools;

pub mod workload;

mod paths;
mod traffic;

use paths::{binary, target_dir};

const DEFAULT_DURATION_SECS: u64 = 30;
const DEFAULT_PORT: u16 = 7878;
const MAX_BASE_PORT: u32 = 65530;
const READY_TIMEOUT: Duration = Duration::from_secs(30);
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const LISTEN_FLAGS: [&str; 6] = [
    "--listen",
    "--http-listen",
    "--ws-listen",
    "--grpc-listen",
    "--redis-listen",
    "--memcached-listen",
];

/// Options for the `demo` command.
pub struct DemoOptions {
    /// Stop after the duration instead of starting `storkv-top`.
    pub headless: bool,
    /// Visible run duration in seconds.
    pub duration_secs: u64,
    /// Base port for the six listeners.
    pub port: u16,
}

/// Parse the `demo` command arguments.
///
/// # Errors
///
/// Returns an error for an unknown option or an out-of-range value.
pub fn parse_options(mut arguments: impl Iterator<Item = String>) -> Result<DemoOptions> {
    let mut options = DemoOptions {
        headless: false,
        duration_secs: DEFAULT_DURATION_SECS,
        port: DEFAULT_PORT,
    };
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--headless" => options.headless = true,
            "--duration-secs" => {
                let value = value(&mut arguments, "--duration-secs")?;
                let seconds = value.parse::<u64>().map_err(|_| {
                    XtaskError::InvalidArgument(format!(
                        "--duration-secs must be a positive integer, got `{value}`"
                    ))
                })?;
                if seconds == 0 {
                    return Err(XtaskError::InvalidArgument(
                        "--duration-secs must be greater than zero".into(),
                    ));
                }
                options.duration_secs = seconds;
            }
            "--port" => {
                let raw = value(&mut arguments, "--port")?;
                let port = raw.parse::<u32>().map_err(|_| {
                    XtaskError::InvalidArgument(format!("--port must be an integer, got `{raw}`"))
                })?;
                if port > MAX_BASE_PORT {
                    return Err(XtaskError::InvalidArgument(format!(
                        "--port must be {MAX_BASE_PORT} or less, got `{raw}`"
                    )));
                }
                options.port = port as u16;
            }
            other => {
                return Err(XtaskError::InvalidArgument(format!(
                    "unknown demo option `{other}`"
                )));
            }
        }
    }
    Ok(options)
}

fn value(arguments: &mut impl Iterator<Item = String>, option: &str) -> Result<String> {
    arguments
        .next()
        .ok_or_else(|| XtaskError::InvalidArgument(format!("{option} requires a value")))
}

/// Build the binaries, start the server, and run the workload.
///
/// # Errors
///
/// Returns an error when a build, spawn, or protocol step fails.
pub fn run(root: &Path, options: &DemoOptions) -> Result<()> {
    test_runner::cargo(
        root,
        &[
            "build",
            "--bin",
            "storkvd",
            "--bin",
            "storkvctl",
            "--bin",
            "storkv-top",
        ],
        "cargo build demo binaries",
    )?;

    let target = target_dir(root);
    let directory = root
        .join("target")
        .join("demo")
        .join(format!("demo-{}", std::process::id()));
    tools::reset_dir(&directory)?;

    let shutdown = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&shutdown);
    ctrlc::set_handler(move || signal.store(true, Ordering::SeqCst)).map_err(|error| {
        XtaskError::Layout(format!("failed to install Ctrl-C handler: {error}"))
    })?;

    let mut command = Command::new(binary(&target, "storkvd"));
    command
        .arg("--data-dir")
        .arg(directory.join("data"))
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    for (index, flag) in LISTEN_FLAGS.iter().enumerate() {
        let port = options.port + index as u16;
        command.arg(flag).arg(format!("127.0.0.1:{port}"));
    }
    let server = command
        .spawn()
        .map_err(|error| XtaskError::MissingTool(format!("storkvd ({error})")))?;
    let mut guard = DemoGuard {
        children: vec![server],
        directory,
        shutdown,
        worker: None,
    };

    wait_ready(options.port)?;
    let started = Instant::now();
    workload::run(options.port, &binary(&target, "storkvctl"))?;

    if options.headless {
        sleep_remaining(started, options.duration_secs, &guard.shutdown);
    } else {
        let worker = {
            let ctl = binary(&target, "storkvctl");
            let shutdown = Arc::clone(&guard.shutdown);
            let port = options.port;
            std::thread::spawn(move || traffic::run(port, &ctl, &shutdown))
        };
        guard.worker = Some(worker);
        let top = Command::new(binary(&target, "storkv-top"))
            .arg("--sock")
            .arg(format!("127.0.0.1:{}", options.port))
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| XtaskError::MissingTool(format!("storkv-top ({error})")))?;
        guard.children.push(top);
        while !guard.shutdown.load(Ordering::SeqCst) {
            if let Some(child) = guard.children.last_mut()
                && child.try_wait()?.is_some()
            {
                break;
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }
    Ok(())
}

fn wait_ready(port: u16) -> Result<()> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let deadline = Instant::now() + READY_TIMEOUT;
    loop {
        if TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(XtaskError::Layout(format!(
                "server did not accept connections on {address} within {READY_TIMEOUT:?}"
            )));
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

fn sleep_remaining(started: Instant, seconds: u64, shutdown: &AtomicBool) {
    let duration = Duration::from_secs(seconds);
    while started.elapsed() < duration && !shutdown.load(Ordering::SeqCst) {
        std::thread::sleep(POLL_INTERVAL);
    }
}

struct DemoGuard {
    children: Vec<Child>,
    directory: PathBuf,
    shutdown: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Drop for DemoGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}
