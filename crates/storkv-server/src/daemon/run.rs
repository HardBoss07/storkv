//! `storkvd` daemon entry point: load configuration, start the server, and
//! spawn every configured transport listener.

use super::args::Args;
use super::startup;
use crate::{FileConfig, ReplicationRole, Server, TransportOptions, transports};
use clap::{CommandFactory, FromArgMatches};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use storkv_core::backup::{
    BackupCompression, BackupConfig, BackupRetention, CommandPipeSinkConfig,
};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// Run the `storkvd` daemon from command-line arguments.
///
/// # Errors
///
/// Returns an error when configuration is invalid, a listener cannot bind, or
/// the process receives a shutdown failure.
#[expect(
    clippy::too_many_lines,
    reason = "the daemon entry point wires every transport in one place"
)]
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let command = Args::command();
    let initial = command.clone().get_matches();
    let file = match initial.get_one::<PathBuf>("config") {
        Some(path) => FileConfig::load(path)?,
        None => FileConfig::default(),
    };
    let args = Args::from_arg_matches(&file.apply_to(command).get_matches())?;
    let scopes = file.scope_options()?;
    startup::validate_listen_addrs(&args)?;
    let admin_token = startup::resolve_admin_token(&args)?;
    if args.strict_admin
        && admin_token.is_none()
        && args.admin_sock.is_none()
        && !args.http_admin
        && !args.ws_admin
        && !args.grpc_admin
    {
        eprintln!(
            "warning: --strict-admin is set but no admin token or admin listener is configured; admin-only requests will be rejected"
        );
    }
    // An empty password would authenticate every client, so treat it as unset.
    let redis_password = args
        .redis_password
        .clone()
        .filter(|password| !password.is_empty())
        .or_else(|| admin_token.clone());
    let role = ReplicationRole::parse(&args.role)
        .map_err(|detail| std::io::Error::new(std::io::ErrorKind::InvalidInput, detail))?;
    let transports = startup::transport_summary(&args);
    let no_banner = args.no_banner || startup::json_logging_enabled();
    storkv_core::banner::print_startup_banner(&args.listen, scopes.len(), &transports, no_banner)?;
    let server = Arc::new(
        Server::new(args.data_dir)?
            .with_role(role)
            .with_primary_uri(args.primary_uri.clone())
            .with_strict_admin(args.strict_admin)
            .with_admin_token(admin_token.clone())
            .with_redis_password(redis_password),
    );
    startup::provision_scopes(&server, &scopes)?;

    let backup_handle = if let Some(backup_dir) = &args.backup_dir {
        let compression = BackupCompression::parse(&args.backup_compression)?;
        let mut config = match &args.backup_pipe_cmd {
            Some(program) => {
                let mut pipe = CommandPipeSinkConfig::new(program.clone());
                pipe.args.clone_from(&args.backup_pipe_args);
                pipe.compression = compression;
                BackupConfig::command(backup_dir.clone(), pipe)?
            }
            None => BackupConfig::local(backup_dir.clone()),
        };
        config = config
            .with_full_backup_interval(Duration::from_secs(args.backup_interval_secs))
            .with_retention(BackupRetention {
                max_full_backups: args.backup_retention,
                ..BackupRetention::default()
            })
            .with_wal_shipping(args.backup_ship_wal)
            .with_compression(compression);
        println!("storkvd backups enabled at {}", backup_dir.display());
        Some(server.db().start_auto_backup(config)?)
    } else {
        None
    };

    let tls_acceptor = match (&args.tls_cert, &args.tls_key) {
        (Some(certificate), Some(key)) => Some(crate::tls::load_acceptor(certificate, key)?),
        (None, None) => None,
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "TLS requires both --tls-cert and --tls-key",
            )
            .into());
        }
    };

    let client_listener = TcpListener::bind(&args.listen).await?;
    let server_client = server.clone();
    let client_task = if let Some(acceptor) = tls_acceptor {
        println!("storkvd listening on {} (TLS)", args.listen);
        tokio::spawn(async move {
            let _ = server_client
                .run_tls_listener(client_listener, acceptor, false)
                .await;
        })
    } else {
        println!("storkvd listening on {}", args.listen);
        tokio::spawn(async move {
            let _ = server_client.run_tcp_listener(client_listener, false).await;
        })
    };

    let admin_task = if let Some(admin_addr) = args.admin_sock {
        let server_admin = server.clone();
        #[cfg(unix)]
        if storkv_proto::is_unix_socket_addr(&admin_addr) {
            let path = storkv_proto::unix_socket_path(&admin_addr);
            if let Some(parent) = std::path::Path::new(path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
                std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
            }
            let _ = std::fs::remove_file(path);
            let admin_listener = tokio::net::UnixListener::bind(path)?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            println!("storkvd admin listening on unix:{path}");
            Some(tokio::spawn(async move {
                let _ = server_admin.run_uds_listener(admin_listener, true).await;
            }))
        } else {
            let admin_listener = TcpListener::bind(&admin_addr).await?;
            println!("storkvd admin listening on {admin_addr}");
            Some(tokio::spawn(async move {
                let _ = server_admin.run_tcp_listener(admin_listener, true).await;
            }))
        }
        #[cfg(not(unix))]
        {
            let admin_listener = TcpListener::bind(&admin_addr).await?;
            println!("storkvd admin listening on {admin_addr}");
            Some(tokio::spawn(async move {
                let _ = server_admin.run_tcp_listener(admin_listener, true).await;
            }))
        }
    } else {
        None
    };

    let mut transport_tasks: Vec<JoinHandle<()>> = Vec::new();
    let replica_task = server.spawn_replica();
    if let Some(uri) = &args.primary_uri {
        println!("storkvd role {role:?}, primary {uri}");
    }

    if let Some(address) = &args.http_listen {
        let listener = TcpListener::bind(address).await?;
        let options = TransportOptions::new(args.http_admin, admin_token.clone());
        let task_server = server.clone();
        println!("storkvd http listening on {address}");
        transport_tasks.push(tokio::spawn(async move {
            let _ = transports::serve_http_tcp(task_server, listener, options).await;
        }));
    }

    if let Some(address) = &args.ws_listen {
        let listener = TcpListener::bind(address).await?;
        let options = TransportOptions::new(args.ws_admin, admin_token.clone());
        let task_server = server.clone();
        println!("storkvd websocket listening on {address}");
        transport_tasks.push(tokio::spawn(async move {
            let _ = transports::serve_ws_tcp(task_server, listener, options).await;
        }));
    }

    if let Some(address) = &args.grpc_listen {
        let listener = TcpListener::bind(address).await?;
        let options = TransportOptions::new(args.grpc_admin, admin_token.clone());
        let task_server = server.clone();
        println!("storkvd grpc listening on {address}");
        transport_tasks.push(tokio::spawn(async move {
            if let Err(error) = transports::serve_grpc_tcp(task_server, listener, options).await {
                eprintln!("storkvd grpc listener stopped: {error}");
            }
        }));
    }

    if let Some(address) = &args.redis_listen {
        let listener = TcpListener::bind(address).await?;
        let task_server = server.clone();
        println!("storkvd redis listening on {address}");
        transport_tasks.push(tokio::spawn(async move {
            let _ = crate::compat::serve_redis_tcp(task_server, listener).await;
        }));
    }

    if let Some(address) = &args.memcached_listen {
        let listener = TcpListener::bind(address).await?;
        let task_server = server.clone();
        println!("storkvd memcached listening on {address}");
        transport_tasks.push(tokio::spawn(async move {
            let _ = crate::compat::serve_memcached_tcp(task_server, listener).await;
        }));
    }

    tokio::signal::ctrl_c().await?;
    println!("Shutting down storkvd...");
    if let Some(handle) = &backup_handle {
        handle.shutdown()?;
    }
    let _ = server.shutdown_handle().send(());

    let _ = client_task.await;
    if let Some(task) = admin_task {
        let _ = task.await;
    }
    for task in transport_tasks {
        let _ = task.await;
    }
    if let Some(task) = replica_task {
        task.abort();
    }

    Ok(())
}
