//! Publish the workspace crates to crates.io in dependency order.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::error::{Result, XtaskError};
use crate::metadata;

/// Crates in topological dependency order.
pub const CRATES: [&str; 9] = [
    "storkv-proto",
    "storkv-core",
    "storkv-client",
    "storkv-server",
    "storkv-sdk",
    "storkv-cli",
    "storkv-tui",
    "storkv-ffi",
    "storkv",
];

/// Options for the `publish-crates` command.
pub struct PublishOptions {
    /// Build and verify every crate without uploading.
    pub dry_run: bool,
    /// Seconds to wait between crates so the index can update.
    pub inter_crate_delay_secs: u64,
    /// Seconds to back off when crates.io rate-limits a publish.
    pub rate_limit_backoff_secs: u64,
}

impl Default for PublishOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            inter_crate_delay_secs: 25,
            rate_limit_backoff_secs: 70,
        }
    }
}

/// Parse the `publish-crates` options.
///
/// # Errors
///
/// Returns an error for an unknown option or a non-numeric delay.
pub fn parse_options(mut arguments: impl Iterator<Item = String>) -> Result<PublishOptions> {
    let mut options = PublishOptions::default();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--dry-run" => options.dry_run = true,
            "--inter-crate-delay-secs" => {
                options.inter_crate_delay_secs =
                    parse_seconds(&mut arguments, "--inter-crate-delay-secs")?;
            }
            "--rate-limit-backoff-secs" => {
                options.rate_limit_backoff_secs =
                    parse_seconds(&mut arguments, "--rate-limit-backoff-secs")?;
            }
            other => {
                return Err(XtaskError::InvalidArgument(format!(
                    "unknown publish-crates option `{other}`"
                )));
            }
        }
    }
    Ok(options)
}

fn parse_seconds(arguments: &mut impl Iterator<Item = String>, option: &str) -> Result<u64> {
    let value = arguments
        .next()
        .ok_or_else(|| XtaskError::InvalidArgument(format!("{option} requires a value")))?;
    value.parse::<u64>().map_err(|_| {
        XtaskError::InvalidArgument(format!("{option} must be a non-negative integer"))
    })
}

/// Return the crates.io sparse-index path for a crate name.
pub fn index_url(name: &str) -> String {
    let path = match name.len() {
        1 => format!("1/{name}"),
        2 => format!("2/{name}"),
        3 => format!("3/{}/{name}", &name[..1]),
        _ => format!("{}/{}/{name}", &name[..2], &name[2..4]),
    };
    format!("https://index.crates.io/{path}")
}

/// Publish each crate in order, skipping versions already on crates.io.
///
/// # Errors
///
/// Returns an error when a crate is not inside the workspace, a publish fails,
/// or a rate-limited publish still fails after ten attempts.
pub fn run(root: &Path, options: &PublishOptions) -> Result<()> {
    let version = metadata::workspace_version(root)?;
    for name in CRATES {
        if published(name, &version) {
            println!("skip {name} {version}: already published");
            continue;
        }
        publish(root, name, options)?;
        if !options.dry_run && options.inter_crate_delay_secs > 0 {
            println!(
                "waiting {}s for the crates.io index",
                options.inter_crate_delay_secs
            );
            std::thread::sleep(Duration::from_secs(options.inter_crate_delay_secs));
        }
    }
    Ok(())
}

fn publish(root: &Path, name: &str, options: &PublishOptions) -> Result<()> {
    for attempt in 1..=10 {
        let mut command = Command::new("cargo");
        command
            .current_dir(root)
            .args(["publish", "-p", name, "--locked"]);
        if options.dry_run {
            command.args(["--dry-run", "--allow-dirty"]);
        }
        let output = command.output()?;
        if output.status.success() {
            if options.dry_run {
                println!("dry-run ok {name}");
            } else {
                println!("published {name}");
            }
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.trim().is_empty() {
            println!("{}", stdout.trim());
        }
        if options.dry_run && stderr.contains("no matching package named") {
            package_check(root, name)?;
            println!("package check {name}: dependency is not on crates.io yet");
            return Ok(());
        }
        if !options.dry_run && attempt < 10 && is_retryable(&stderr) {
            println!(
                "crates.io not ready for {name}; retrying in {}s (attempt {attempt}/10)",
                options.rate_limit_backoff_secs
            );
            std::thread::sleep(Duration::from_secs(options.rate_limit_backoff_secs));
            continue;
        }
        return Err(XtaskError::Command {
            program: format!("cargo publish -p {name}"),
            status: output.status.code(),
            stderr,
        });
    }
    Err(XtaskError::Command {
        program: format!("cargo publish -p {name}"),
        status: None,
        stderr: "retries exhausted".into(),
    })
}

fn is_retryable(detail: &str) -> bool {
    let detail = detail.to_ascii_lowercase();
    detail.contains("429")
        || detail.contains("rate limit")
        || detail.contains("try again after")
        || detail.contains("no matching package named")
        || detail.contains("failed to select a version")
}

/// List the files that `cargo package` would include for one crate.
fn package_check(root: &Path, name: &str) -> Result<()> {
    let output = Command::new("cargo")
        .current_dir(root)
        .args(["package", "-p", name, "--allow-dirty", "--list"])
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(XtaskError::Command {
        program: format!("cargo package -p {name} --list"),
        status: output.status.code(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

fn published(name: &str, version: &str) -> bool {
    let Ok(output) = Command::new("curl")
        .args(["-fsSL", &index_url(name)])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let body = String::from_utf8_lossy(&output.stdout);
    body.contains(&format!("\"vers\":\"{version}\""))
}
