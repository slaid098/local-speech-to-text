//! Binary entry point for `tinyasr-server`.

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use tinyasr_server::api::{self, ApiState, DEFAULT_MAX_BODY_BYTES};
use tinyasr_server::cli::{Cli, Command, ModelsCommand};
use tinyasr_server::config::{self, Config, ConfigOverrides};
use tinyasr_server::engine::TinyAsrEngine;
use tinyasr_server::models::{self, ModelPaths};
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
    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => serve(config).await,
        Command::Models { command } => run_models(command, &config),
    }
}

fn env_lookup(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

fn run_models(command: ModelsCommand, config: &Config) -> Result<(), Box<dyn Error>> {
    let paths = models::model_paths(&config.models_dir, &config.pack);
    match command {
        ModelsCommand::Install => {
            let installed = models::install(&config.models_dir, &config.pack)?;
            println!("models dir: {}", config.models_dir.display());
            println!("model: {}", installed.asr.display());
            println!("vad: {}", installed.vad.display());
        }
        ModelsCommand::List => print_models(config, &paths),
    }
    Ok(())
}

fn print_models(config: &Config, paths: &ModelPaths) {
    println!("models dir: {}", config.models_dir.display());
    println!("pack: {}", config.pack);
    println!("{}: {}", paths.asr.display(), presence(&paths.asr));
    println!("{}: {}", paths.vad.display(), presence(&paths.vad));
}

fn presence(path: &Path) -> &'static str {
    if path.exists() { "present" } else { "missing" }
}

async fn serve(config: Config) -> Result<(), Box<dyn Error>> {
    let paths = models::model_paths(&config.models_dir, &config.pack);
    ensure_models(&paths, &config)?;
    let engine = TinyAsrEngine::load(&paths, &config.pack, &config.language, config.threads)?;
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

fn ensure_models(paths: &ModelPaths, config: &Config) -> Result<(), Box<dyn Error>> {
    if paths.asr.exists() && paths.vad.exists() {
        return Ok(());
    }
    Err(format!(
        "model files for pack {:?} are missing in {}; run `tinyasr-server models install`",
        config.pack,
        config.models_dir.display()
    )
    .into())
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
