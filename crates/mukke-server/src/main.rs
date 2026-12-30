use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, SaltString};
use mukke_api::entities::UserRole;
use mukke_server::app::{self, AppState, Paths};
use mukke_server::bus::Bus;
use mukke_server::config::Config;
use mukke_server::db::Db;
use mukke_server::id::Id;
use mukke_server::ops;
use mukke_server::time::now_ms;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("serve") => serve(args.any(|arg| arg == "--mock")).await,
        Some("openapi") => {
            println!("{}", serde_json::to_string_pretty(&app::openapi())?);
            Ok(())
        }
        Some("dev-seed") => dev_seed().await,
        _ => {
            eprintln!("usage: mukke-server serve [--mock] | openapi | dev-seed");
            std::process::exit(2);
        }
    }
}

async fn serve(mock: bool) -> anyhow::Result<()> {
    let config = Config::from_env()?;
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(&config.log))
        .with(tracing_subscriber::fmt::layer())
        .with(ops::LogMetrics)
        .init();
    tracing::info!("mukke {} ({})", ops::VERSION, ops::COMMIT);
    let paths = Paths::new(&config);
    std::fs::create_dir_all(&paths.data).context("create data dir")?;
    std::fs::create_dir_all(paths.artwork()).context("create artwork dir")?;
    std::fs::create_dir_all(paths.artwork_cache()).context("create artwork cache")?;
    std::fs::create_dir_all(paths.transcode_cache()).context("create transcode cache")?;
    std::fs::create_dir_all(paths.ingest()).context("create ingest dir")?;
    std::fs::create_dir_all(paths.backup()).context("create backup dir")?;
    std::fs::create_dir_all(&paths.music).context("create music dir")?;
    let db = Arc::new(Db::connect(&paths.db()).await?);
    let state = AppState {
        config: config.clone(),
        db,
        bus: Bus::new(),
        paths,
    };
    app::start(&state).await?;
    let router = app::router(state.clone(), mock);
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .with_context(|| format!("bind {}", config.bind))?;
    tracing::info!("listening on http://{}", listener.local_addr()?);
    if let Some(address) = config.metrics_bind {
        let listener = tokio::net::TcpListener::bind(address)
            .await
            .with_context(|| format!("bind {address}"))?;
        tracing::info!("metrics on http://{}/metrics", listener.local_addr()?);
        tokio::spawn(axum::serve(listener, ops::metrics_router(state.clone())).into_future());
    }
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = shutdown_rx.await;
        })
        .await
        .context("serve")
    });
    ops::wait_for_signal().await;
    let _ = shutdown_tx.send(());
    ops::shutdown(&state).await;
    match tokio::time::timeout(std::time::Duration::from_secs(5), server).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(Ok(Err(error))) => Err(error),
        Ok(Err(error)) => Err(anyhow::anyhow!("serve task: {error}")),
        Err(_) => {
            tracing::warn!("server did not drain within 5 s");
            Ok(())
        }
    }
}

async fn dev_seed() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    let paths = Paths::new(&config);
    std::fs::create_dir_all(&paths.data).context("create data dir")?;
    std::fs::create_dir_all(&paths.music).context("create music dir")?;
    let db = Db::connect(&paths.db()).await?;
    let mut writer = db.writer.lock().await;
    let exists = sqlx::query_scalar!("SELECT username FROM users WHERE username = ?", "dev")
        .fetch_optional(&mut *writer)
        .await?;
    if exists.is_none() {
        let mut salt_bytes = [0u8; 16];
        getrandom::fill(&mut salt_bytes).context("system randomness")?;
        let salt = SaltString::encode_b64(&salt_bytes)
            .map_err(|error| anyhow::anyhow!("salt: {error}"))?;
        let hash = Argon2::default()
            .hash_password(b"dev", &salt)
            .map_err(|error| anyhow::anyhow!("hash password: {error}"))?
            .to_string();
        let now = now_ms();
        let id = Id::new();
        sqlx::query!(
            "INSERT INTO users (id, username, password_hash, role, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            id,
            "dev",
            hash,
            UserRole::Admin,
            now,
            now
        )
        .execute(&mut *writer)
        .await?;
        println!("created user dev with password dev");
    }
    drop(writer);
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let copied = copy_tree(&source, &paths.music)?;
    println!("copied {copied} fixtures into {}", paths.music.display());
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path) -> anyhow::Result<usize> {
    let mut copied = 0;
    for entry in std::fs::read_dir(source)
        .with_context(|| format!("read fixtures at {}", source.display()))?
    {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            std::fs::create_dir_all(&target)?;
            copied += copy_tree(&entry.path(), &target)?;
        } else if !target.exists() {
            std::fs::copy(entry.path(), &target)?;
            copied += 1;
        }
    }
    Ok(copied)
}
