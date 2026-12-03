//! `storkv-top`: live terminal diagnostics dashboard for `StorKV`.

use crate::{
    AdminPoll, BackupPoll, DashboardSnapshot, TelemetryPoll, TopArgs, fetch_dashboard_with_token,
    is_quit_key, render_dashboard_full,
};
use clap::Parser;
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, IsTerminal};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Maximum time to wait for one key event before the loop redraws.
const KEY_POLL_INTERVAL: Duration = Duration::from_millis(50);
/// Maximum time one background telemetry fetch may take.
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

/// Run the `storkv-top` dashboard from command-line arguments.
///
/// # Errors
///
/// Returns an error when the terminal cannot enter raw mode, the output is not
/// an interactive terminal, or a render call fails.
pub async fn run() -> io::Result<()> {
    let args = TopArgs::parse();
    if !io::stdout().is_terminal() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "storkv-top requires an interactive terminal; redirecting output is not supported",
        ));
    }
    let started = Instant::now();

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let interval = Duration::from_millis(args.interval_ms.max(1));
    let cancel = Arc::new(AtomicBool::new(false));
    let (snapshot_tx, mut snapshot_rx) = mpsc::channel(1);
    let poller = tokio::spawn(poll_dashboard(
        args.sock.clone(),
        args.admin_token.clone(),
        interval,
        snapshot_tx,
        Arc::clone(&cancel),
    ));

    let mut telemetry = TelemetryPoll::default();
    let mut admin = AdminPoll::default();
    let mut backup = BackupPoll::default();
    let mut ops_observed = 0_u64;
    let mut previous_ops = 0_u64;
    let mut dirty = true;

    loop {
        while let Ok(snapshot) = snapshot_rx.try_recv() {
            count_ops(&snapshot, &mut previous_ops, &mut ops_observed);
            telemetry = snapshot.telemetry;
            admin = snapshot.admin;
            backup = snapshot.backup;
            dirty = true;
        }

        if dirty {
            terminal.draw(|frame| render_dashboard_full(frame, &telemetry, &admin, &backup))?;
            dirty = false;
        }

        if event::poll(KEY_POLL_INTERVAL)?
            && let Event::Key(key_event) = event::read()?
            && is_quit_key(&key_event)
        {
            break;
        }
    }

    // Stop the poller without waiting for an in-flight network request.
    cancel.store(true, Ordering::Relaxed);
    poller.abort();

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    storkv_core::banner::print_shutdown_summary(&args.sock, started.elapsed(), ops_observed)?;

    Ok(())
}

/// Count the write and read operations seen since the previous snapshot.
const fn count_ops(snapshot: &DashboardSnapshot, previous_ops: &mut u64, ops_observed: &mut u64) {
    let total_ops = snapshot
        .telemetry
        .writes_total
        .saturating_add(snapshot.telemetry.reads_total);
    let delta = if total_ops >= *previous_ops {
        total_ops - *previous_ops
    } else {
        total_ops
    };
    *ops_observed = ops_observed.saturating_add(delta);
    *previous_ops = total_ops;
}

/// Poll the server in the background and forward fresh snapshots.
async fn poll_dashboard(
    socket: String,
    admin_token: Option<String>,
    interval: Duration,
    snapshot_tx: mpsc::Sender<DashboardSnapshot>,
    cancel: Arc<AtomicBool>,
) {
    while !cancel.load(Ordering::Relaxed) {
        let fetch = fetch_dashboard_with_token(&socket, admin_token.as_deref());
        if let Ok(Ok(snapshot)) = tokio::time::timeout(FETCH_TIMEOUT, fetch).await
            && snapshot_tx.send(snapshot).await.is_err()
        {
            return;
        }
        tokio::time::sleep(interval).await;
    }
}
