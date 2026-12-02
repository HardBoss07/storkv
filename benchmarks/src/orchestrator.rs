//! Docker tier provisioning and SIGKILL recovery audit.

use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::{Duration, Instant};

use storkv_client::{ScopeHandle, SyncClient};

use crate::cli::{Args, Tier};
use crate::error::{BenchError, Result};

const NETWORK: &str = "kv-bench-net";
const VOLUME: &str = "kv_bench_vol";
const CONTAINER: &str = "kv-target";
const CHAOS_HOST_PORT: u16 = 37878;
const SENTINEL_KEY: &[u8] = b"chaos:sentinel";
const SENTINEL_VALUE: &[u8] = b"crash-durable";

/// Run the orchestrator action selected on the command line.
///
/// # Errors
///
/// Returns an error when a Docker command cannot start or fails.
pub fn run(args: &Args) -> Result<()> {
    if args.purge {
        purge();
        return Ok(());
    }
    let tier = args.tier.unwrap_or(Tier::T2);
    if args.chaos {
        return chaos(&args.docker_image);
    }
    provision(tier, &args.docker_image)
}

fn provision(tier: Tier, image: &str) -> Result<()> {
    let _ = docker(&["network", "create", NETWORK]);
    let _ = docker(&["volume", "create", VOLUME]);
    let _ = docker(&["rm", "-f", CONTAINER]);
    let cpuset = tier.cpuset();
    let memory = tier.memory();
    let output = docker(&[
        "run",
        "-d",
        "--rm",
        "--name",
        CONTAINER,
        "--network",
        NETWORK,
        "--cpuset-cpus",
        cpuset,
        "--memory",
        memory,
        "--memory-swap",
        memory,
        "-v",
        &format!("{VOLUME}:/data"),
        image,
    ])?;
    println!(
        "tier {:?}: cpuset={cpuset} memory={memory} container={}",
        tier,
        output.trim()
    );
    Ok(())
}

fn purge() {
    let _ = docker(&["rm", "-f", CONTAINER]);
    let _ = docker(&["volume", "rm", "-f", VOLUME]);
    let _ = docker(&["network", "rm", NETWORK]);
    println!("purged {NETWORK}, {VOLUME}, and {CONTAINER}");
}

fn chaos(image: &str) -> Result<()> {
    println!("starting container...");
    let _ = docker(&["rm", "-f", CONTAINER]);
    docker(&[
        "run",
        "-d",
        "--name",
        CONTAINER,
        "-p",
        &format!("127.0.0.1:{CHAOS_HOST_PORT}:7878"),
        "-v",
        &format!("{VOLUME}:/data"),
        image,
    ])?;
    println!("waiting for health...");
    wait_ready()?;
    println!("writing sentinel...");
    let address = format!("127.0.0.1:{CHAOS_HOST_PORT}");
    let scope = default_scope();
    {
        let client = SyncClient::connect(&address)?;
        client.put(&scope, SENTINEL_KEY, SENTINEL_VALUE)?;
        if client.get(&scope, SENTINEL_KEY)?.as_deref() != Some(SENTINEL_VALUE) {
            return Err(sentinel_error("sentinel write was not acknowledged"));
        }
    }
    println!("sending SIGKILL...");
    docker(&["kill", "-s", "SIGKILL", CONTAINER])?;
    println!("restarting container...");
    docker(&["start", CONTAINER])?;
    println!("waiting for health...");
    let ready = wait_ready()?;
    let recovered = SyncClient::connect(&address)?.get(&scope, SENTINEL_KEY)?;
    if recovered.as_deref() != Some(SENTINEL_VALUE) {
        return Err(sentinel_error(
            "sentinel key is missing or changed after SIGKILL",
        ));
    }
    println!(
        "{}",
        serde_json::json!({
            "time_to_ready_secs": ready.as_secs(),
            "time_to_ready_ms": ready.as_millis() as u64,
            "integrity_percent": 100,
            "sentinel_verified": true,
        })
    );
    Ok(())
}

fn sentinel_error(detail: &str) -> BenchError {
    BenchError::Command {
        program: "storkv-client".into(),
        detail: detail.into(),
    }
}

fn default_scope() -> ScopeHandle {
    ScopeHandle {
        scope_id: 0,
        name: "default".to_owned(),
    }
}

fn wait_ready() -> Result<Duration> {
    let started = Instant::now();
    for _ in 0..40 {
        if health() {
            return Ok(started.elapsed());
        }
        if !container_running()? {
            return Err(BenchError::Command {
                program: "docker".into(),
                detail: "container exited before it became healthy".into(),
            });
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(BenchError::Command {
        program: "docker".into(),
        detail: "container did not become healthy".into(),
    })
}

fn container_running() -> Result<bool> {
    let state = docker(&["inspect", "-f", "{{.State.Running}}", CONTAINER])?;
    Ok(state.trim() == "true")
}

fn health() -> bool {
    let address = format!("127.0.0.1:{CHAOS_HOST_PORT}");
    let target = SocketAddr::from(([127, 0, 0, 1], CHAOS_HOST_PORT));
    let probe = Duration::from_millis(500);
    if TcpStream::connect_timeout(&target, probe).is_err() {
        return false;
    }
    SyncClient::connect(&address).is_ok_and(|client| client.health_check().is_ok())
}

fn docker(arguments: &[&str]) -> Result<String> {
    let output = Command::new("docker")
        .args(arguments)
        .output()
        .map_err(|error| BenchError::Command {
            program: "docker".into(),
            detail: error.to_string(),
        })?;
    if !output.status.success() {
        return Err(BenchError::Command {
            program: "docker".into(),
            detail: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
