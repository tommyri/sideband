//! `init` and `run`. The library does not bind sockets until [`run`].

use std::{path::PathBuf, sync::Arc, time::Duration};

use metrics_exporter_prometheus::PrometheusBuilder;
use ss_net::server::Endpoint;
use tokio::{net::TcpListener, sync::watch, time::timeout};
use tracing_subscriber::{EnvFilter, fmt::writer::MakeWriterExt};

use crate::{
    auth, backup,
    config::{self, Config, TlsMode},
    connection,
    db::{self, Pool, settings},
    http,
    storage::UploadPolicy,
};

/// `init`: create the config, database, and TLS identity, then print the
/// owner invite and fingerprint.
pub async fn init(data_dir: PathBuf) -> Result<(), Error> {
    let path = config::ensure_file(&data_dir)?;
    let config = config::load(&data_dir)?;
    let _logs = init_logging(&data_dir, config.logging.json);
    let pool = Pool::open(data_dir.join("socialspeak.db")).await?;
    apply_settings(&pool, &config).await?;
    print_invite(&pool).await?;
    let fingerprint = crate::tls::self_signed_fingerprint(&data_dir).await?;
    println!("fingerprint: {fingerprint}");
    println!("config: {}", path.display());
    Ok(())
}

/// Loads the config and returns it. A typo'd key fails.
pub fn check(data_dir: &std::path::Path) -> Result<Config, Error> {
    Ok(config::load(data_dir)?)
}

/// Prints the certificate fingerprint, creating a self-signed identity when
/// the data directory does not have one yet.
pub async fn fingerprint(data_dir: PathBuf) -> Result<(), Error> {
    let text = if config::path_in(&data_dir).is_file() {
        let config = config::load(&data_dir)?;
        crate::tls::current_fingerprint(&config, &data_dir).await?
    } else {
        crate::tls::self_signed_fingerprint(&data_dir).await?
    };
    println!("fingerprint: {text}");
    Ok(())
}

/// Replaces the self-signed identity. Clients with the old pin re-prompt.
pub async fn rotate(data_dir: PathBuf) -> Result<(), Error> {
    if config::path_in(&data_dir).is_file() {
        let config = config::load(&data_dir)?;
        if config.tls.mode != TlsMode::SelfSigned {
            return Err(Error::Rotate);
        }
    }
    let fingerprint = crate::tls::rotate_self_signed(&data_dir).await?;
    println!("fingerprint: {fingerprint}");
    Ok(())
}

/// Online database snapshot plus the attachments tree. False when the backup
/// was saved without attachment files that are missing from the disk.
pub async fn backup(data_dir: PathBuf, destination: PathBuf) -> Result<bool, Error> {
    let pool = Pool::open(data_dir.join("socialspeak.db")).await?;
    let report = backup::write(&pool, &data_dir, &destination).await?;
    for path in &report.missing {
        eprintln!("backup: attachment file is missing: {path}");
    }
    if let Some(error) = report.unflushed {
        eprintln!("backup: saved, but its folder could not be flushed to disk: {error}");
    }
    let destination = destination.display();
    match report.missing.len() {
        0 => println!("backup: {destination}"),
        1 => println!("backup: {destination} (incomplete: 1 attachment file missing)"),
        count => println!("backup: {destination} (incomplete: {count} attachment files missing)"),
    }
    Ok(report.missing.is_empty())
}

/// Authenticated QUIC, public HTTP, and the internal listener.
///
/// SIGTERM and Ctrl-C notice connected clients, close them, and checkpoint
/// SQLite. The drain is bounded so a stuck peer cannot hold the process.
pub async fn run(data_dir: PathBuf) -> Result<(), Error> {
    config::ensure_file(&data_dir)?;
    let config = config::load(&data_dir)?;
    let _logs = init_logging(&data_dir, config.logging.json);
    let metrics = PrometheusBuilder::new()
        .install_recorder()
        .map_err(|_| Error::Metrics)?;
    let pool = Arc::new(Pool::open(data_dir.join("socialspeak.db")).await?);
    apply_settings(&pool, &config).await?;
    print_invite(&pool).await?;
    let server = open_server(&pool, &config, &data_dir).await?;
    let identity = crate::tls::prepare(&config, &data_dir).await?;
    let fingerprint = identity.fingerprint_text();
    let https = identity.https_config();
    println!("fingerprint: {fingerprint}");
    let endpoint = Endpoint::bind_resolver(config.server.bind_quic, identity.resolver())?;
    let public = TcpListener::bind(config.server.bind_http).await?;
    let internal = TcpListener::bind(config.internal.bind).await?;
    println!(
        "listening quic={} https={} internal={}",
        endpoint.local_addr()?,
        public.local_addr()?,
        internal.local_addr()?
    );
    tracing::info!(
        public_host = %config.server.public_host,
        %fingerprint,
        "authenticated server listening"
    );
    let (stop_tx, stop_rx) = watch::channel(false);
    let quic = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
    let site = tokio::spawn(listen_tls(
        public,
        http::hardening::harden(
            server
                .public_routes()
                .merge(http::info::router(
                    Arc::clone(&pool),
                    identity.fingerprint_slot(),
                ))
                .merge(http::join::router(config.tls.mode))
                .merge(identity.challenge_routes()),
        ),
        https,
        stop_rx.clone(),
    ));
    let redirect = match identity.redirect() {
        Some((addr, app)) => {
            let listener = TcpListener::bind(addr).await?;
            Some(tokio::spawn(listen(listener, app, stop_rx.clone())))
        }
        None => None,
    };
    let probe = tokio::spawn(listen(
        internal,
        http::internal::router(Arc::clone(&server), metrics),
        stop_rx,
    ));
    wait_for_stop().await;
    server.shutdown();
    endpoint.close(crate::registry::CLOSE_SHUTDOWN, b"server shutdown");
    let _ = stop_tx.send(true);
    let _ = timeout(Duration::from_millis(1500), quic).await;
    let _ = timeout(Duration::from_millis(200), site).await;
    let _ = timeout(Duration::from_millis(200), probe).await;
    if let Some(task) = redirect {
        let _ = timeout(Duration::from_millis(200), task).await;
    }
    pool.checkpoint().await?;
    drop(identity);
    tracing::info!("server stopped");
    Ok(())
}

async fn open_server(
    pool: &Arc<Pool>,
    config: &Config,
    data_dir: &std::path::Path,
) -> Result<Arc<connection::Server>, Error> {
    let policy = UploadPolicy {
        max_bytes: config.limits.upload_max_bytes,
        emoji: config.limits.emoji_ceilings(),
        reactions: config.limits.reaction_ceilings(),
        ..UploadPolicy::default()
    };
    Ok(Arc::new(
        connection::Server::open_with(Arc::clone(pool), policy)
            .await?
            .with_gifbox_key(std::env::var("SIDEBAND_GIFBOX_API_KEY").ok())
            .with_thumbnail_cache(
                data_dir.join("thumbnails"),
                config.previews.image_cache_bytes,
            )
            .await,
    ))
}

async fn listen(listener: TcpListener, app: axum::Router, mut stop: watch::Receiver<bool>) {
    http::hardening::serve(listener, app, async move {
        let _ = stop.changed().await;
    })
    .await;
}

async fn listen_tls(
    listener: TcpListener,
    app: axum::Router,
    config: Arc<rustls::ServerConfig>,
    mut stop: watch::Receiver<bool>,
) {
    http::hardening::serve_tls(listener, app, config, async move {
        let _ = stop.changed().await;
    })
    .await;
}

async fn print_invite(pool: &Pool) -> Result<(), Error> {
    if let Some(code) = auth::ensure_owner_invite(pool).await? {
        println!("owner invite: {code}");
    }
    Ok(())
}

async fn apply_settings(pool: &Pool, config: &Config) -> Result<(), Error> {
    use sqlx::Connection;
    let mut writer = pool.write().await;
    let mut conn = writer.begin().await.map_err(db::Error::from)?;
    let previous = settings::get(&mut conn, "configured_server_name").await?;
    if previous.is_none_or(|s| s.value != config.server.name) {
        settings::clear_name_editor(&mut conn).await?;
        settings::set(&mut conn, settings::NAME, &config.server.name).await?;
        settings::set(&mut conn, "configured_server_name", &config.server.name).await?;
        settings::set(
            &mut conn,
            settings::PROFILE_REVISION,
            &ss_core::Id::generate().to_string(),
        )
        .await?;
    }
    let enabled = if config.previews.enabled { "on" } else { "off" };
    settings::set(&mut conn, "link_previews", enabled).await?;
    settings::set(&mut conn, "link_preview_allow", &config.previews.allow).await?;
    settings::set(&mut conn, "link_preview_deny", &config.previews.deny).await?;
    crate::previews::configure_relays(&mut conn, &config.previews).await?;
    conn.commit().await.map_err(db::Error::from)?;
    Ok(())
}

/// File rotation under `logs/` plus stderr. The guard flushes on drop.
pub fn init_logging(
    data_dir: &std::path::Path,
    json: bool,
) -> tracing_appender::non_blocking::WorkerGuard {
    let directory = data_dir.join("logs");
    let _ = std::fs::create_dir_all(&directory);
    let rolling = tracing_appender::rolling::daily(directory, "socialspeak.log");
    let (file, guard) = tracing_appender::non_blocking(rolling);
    let writer = std::io::stderr.and(file);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    if json {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(filter)
            .with_writer(writer)
            .with_ansi(false)
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(writer)
            .with_ansi(false)
            .init();
    }
    guard
}

async fn wait_for_stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = match signal(SignalKind::terminate()) {
            Ok(signal) => signal,
            Err(error) => {
                tracing::debug!(%error, "SIGTERM is not available");
                let _ = tokio::signal::ctrl_c().await;
                return;
            }
        };
        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    tracing::debug!(%error, "ctrl-c");
                }
            }
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Startup or shutdown failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The config file is missing or invalid.
    #[error(transparent)]
    Config(#[from] config::Error),
    /// SQLite failed.
    #[error(transparent)]
    Database(#[from] db::Error),
    /// The owner invite could not be prepared.
    #[error(transparent)]
    Auth(#[from] auth::Error),
    /// QUIC or the certificate could not be loaded.
    #[error(transparent)]
    Transport(#[from] ss_net::Error),
    /// A socket could not be bound.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The tar could not be written.
    #[error(transparent)]
    Backup(#[from] backup::Error),
    /// The certificate could not be loaded.
    #[error(transparent)]
    Tls(#[from] crate::tls::Error),
    /// `tls rotate` only regenerates a self-signed identity.
    #[error("replace the certificate files; tls rotate only regenerates a self-signed identity")]
    Rotate,
    /// A recorder was already installed in this process.
    #[error("metrics recorder is already installed")]
    Metrics,
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    #[tokio::test]
    async fn ui_name_survives_restart_until_operator_changes_configuration() {
        let dir = tempfile::tempdir().unwrap();
        let pool = Pool::open(dir.path().join("test.db")).await.unwrap();
        let mut config = Config::default();
        apply_settings(&pool, &config).await.unwrap();
        {
            let mut conn = pool.write().await;
            settings::set(&mut conn, settings::NAME, "Community")
                .await
                .unwrap();
            settings::set(&mut conn, "editor.name", "earlier edit")
                .await
                .unwrap();
        }
        apply_settings(&pool, &config).await.unwrap();
        {
            let mut conn = pool.write().await;
            assert!(
                settings::get(&mut conn, "editor.name")
                    .await
                    .unwrap()
                    .is_some()
            );
            assert_eq!(
                settings::get(&mut conn, settings::NAME)
                    .await
                    .unwrap()
                    .unwrap()
                    .value,
                "Community"
            );
        }
        config.server.name = "Operator name".into();
        apply_settings(&pool, &config).await.unwrap();
        let mut conn = pool.write().await;
        assert!(
            settings::get(&mut conn, "editor.name")
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            settings::get(&mut conn, settings::NAME)
                .await
                .unwrap()
                .unwrap()
                .value,
            "Operator name"
        );
    }
}
