//! Child-process execution for a command-pipe backup.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::error::{Result, StorkvError};

use super::CommandPipeSink;
use super::archive::{self, ArchiveEntry};

/// How often the parent checks whether the child exited.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Environment variables that a child needs to start a program.
///
/// The child inherits only these names. Secrets such as tokens, cloud
/// credentials, and proxy passwords never reach the operator program.
const ALLOWED_ENV: &[&str] = &[
    "PATH",
    "PATHEXT",
    "SystemRoot",
    "SYSTEMROOT",
    "windir",
    "SYSTEMDRIVE",
    "COMSPEC",
    "TEMP",
    "TMP",
    "TMPDIR",
    "HOME",
    "LANG",
    "LC_ALL",
];

fn sink_error(detail: impl std::fmt::Display) -> StorkvError {
    StorkvError::BackupSink {
        sink: "command-pipe".into(),
        detail: detail.to_string(),
    }
}

/// Clear the inherited environment, then restore only the allowlist.
///
/// # Errors
///
/// Returns `StorkvError::InvalidArgument` when an allowlisted name holds a
/// non-Unicode value.
fn apply_minimal_env(command: &mut Command) -> Result<()> {
    command.env_clear();
    for name in ALLOWED_ENV {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    Ok(())
}

pub(super) fn run_child(sink: &CommandPipeSink, entries: &[ArchiveEntry]) -> Result<()> {
    let mut command = Command::new(&sink.config.program);
    command
        .args(&sink.config.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    apply_minimal_env(&mut command)?;
    let mut child = command.spawn().map_err(|error| {
        sink_error(format!(
            "failed to spawn `{}`: {error}",
            sink.config.program
        ))
    })?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| sink_error("child stdin is unavailable"))?;
    let compression = sink.config.compression;
    let owned_entries = entries.to_vec();
    let writer = std::thread::Builder::new()
        .name("storkv-backup-pipe".into())
        .spawn(move || archive::write_archive(&mut stdin, compression, &owned_entries))
        .map_err(|error| sink_error(format!("failed to start archive writer: {error}")))?;

    let deadline = sink.config.timeout.map(|timeout| Instant::now() + timeout);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(sink_error(format!("failed to wait for child: {error}")));
            }
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            let _ = child.kill();
            let _ = child.wait();
            timed_out = true;
            break None;
        }
        std::thread::sleep(POLL_INTERVAL);
    };

    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    let write_result = writer
        .join()
        .map_err(|_| sink_error("archive writer thread panicked"))
        .and_then(|result| result);

    if timed_out {
        return Err(sink_error("child process exceeded the backup timeout"));
    }
    if let Some(status) = status {
        if !status.success() {
            return Err(sink_error(format!(
                "command exited with {status}: {}",
                stderr.trim()
            )));
        }
    }
    write_result
}
