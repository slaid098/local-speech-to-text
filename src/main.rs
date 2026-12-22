//! Binary entry point for `local-speech-to-text`.

use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use local_speech_to_text::api::{self, ApiState, DEFAULT_MAX_BODY_BYTES};
use local_speech_to_text::cli::Cli;
use local_speech_to_text::config::{self, Config, ConfigOverrides};
use local_speech_to_text::engine::TinyAsrEngine;
use local_speech_to_text::models;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing();
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

async fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    let default_dir = config::default_models_dir(env_lookup);
    let overrides = ConfigOverrides::from(cli.args);
    let config = config::resolve(overrides, env_lookup, default_dir)?;
    serve(config).await
}

fn env_lookup(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

async fn serve(config: Config) -> Result<(), Box<dyn Error>> {
    let paths = models::model_paths(&config.models_dir, &config.pack);
    models::ensure_models_with(&paths, &config.models_dir, &config.pack, |dir, pack| {
        models::install(dir, pack)
    })?;
    let engine = TinyAsrEngine::load(
        &paths,
        &config.pack,
        config.language.as_deref(),
        config.threads,
    )?;
    let state = build_state(engine, &config);
    let model_id = state.model_id.clone();
    let app = api::router(state);
    let address = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&address).await.map_err(|error| {
        std::io::Error::new(error.kind(), format!("failed to bind {address}: {error}"))
    })?;
    let local = listener.local_addr()?;
    tracing::info!(address = %local, model = %model_id, "listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

fn build_state(engine: TinyAsrEngine, config: &Config) -> ApiState {
    let model_id = engine.model_id();
    let languages = engine.languages();
    let default_language = engine.default_language().to_string();
    ApiState {
        transcriber: Arc::new(engine),
        semaphore: Arc::new(Semaphore::new(config.max_concurrent)),
        model_id,
        languages,
        default_language,
        max_body_bytes: DEFAULT_MAX_BODY_BYTES,
    }
}

async fn shutdown_signal() {
    tokio::select! {
        () = ctrl_c() => {},
        () = terminate() => {},
    }
    tracing::info!("shutdown signal received");
}

async fn ctrl_c() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::warn!(%error, "failed to listen for Ctrl-C");
    }
}

#[cfg(unix)]
async fn terminate() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut stream) => {
            stream.recv().await;
        }
        Err(error) => tracing::warn!(%error, "failed to listen for SIGTERM"),
    }
}

#[cfg(not(unix))]
async fn terminate() {
    std::future::pending::<()>().await;
}
