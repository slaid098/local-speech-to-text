//! Server configuration defaults, environment resolution and validation.

use std::path::PathBuf;
use std::str::FromStr;
use std::thread::available_parallelism;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8001;
const DEFAULT_PACK: &str = "en-ru-uk";
const DEFAULT_LANGUAGE: &str = "ru";
const DEFAULT_MAX_CONCURRENT: usize = 2;
const DEFAULT_MAX_THREADS: usize = 16;
const MAX_THREADS: usize = 64;
const MAX_CONCURRENT_LIMIT: usize = 16;

/// Validated runtime configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub models_dir: PathBuf,
    pub pack: String,
    pub language: String,
    pub threads: usize,
    pub max_concurrent: usize,
}

/// Partial configuration supplied by CLI flags.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigOverrides {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub models_dir: Option<PathBuf>,
    pub pack: Option<String>,
    pub language: Option<String>,
    pub threads: Option<usize>,
    pub max_concurrent: Option<usize>,
}

/// Errors returned while resolving configuration.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("invalid {field}: {message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
}

/// Resolves CLI overrides, environment variables and defaults into a config.
pub fn resolve(
    overrides: ConfigOverrides,
    env_lookup: impl Fn(&str) -> Option<String>,
    default_models_dir: PathBuf,
) -> Result<Config, ConfigError> {
    let env = &env_lookup;
    let host = pick_text(env, overrides.host, "TINYASR_HOST", DEFAULT_HOST, "host")?;
    let port = pick_uint(env, overrides.port, "TINYASR_PORT", DEFAULT_PORT, "port")?;
    if port == 0 {
        return Err(invalid("port", "must be between 1 and 65535"));
    }
    let pack = pick_text(env, overrides.pack, "TINYASR_PACK", DEFAULT_PACK, "pack")?;
    let language = pick_text(
        env,
        overrides.language,
        "TINYASR_LANGUAGE",
        DEFAULT_LANGUAGE,
        "language",
    )?;
    let default_threads = default_threads();
    let threads = pick_uint(
        env,
        overrides.threads,
        "TINYASR_THREADS",
        default_threads,
        "threads",
    )?;
    validate_range("threads", threads, MAX_THREADS)?;
    let max_concurrent = pick_uint(
        env,
        overrides.max_concurrent,
        "TINYASR_MAX_CONCURRENT",
        DEFAULT_MAX_CONCURRENT,
        "max_concurrent",
    )?;
    validate_range("max_concurrent", max_concurrent, MAX_CONCURRENT_LIMIT)?;
    let models_dir = pick_models_dir(env, overrides.models_dir, default_models_dir)?;
    Ok(Config {
        host,
        port,
        models_dir,
        pack,
        language,
        threads,
        max_concurrent,
    })
}

fn pick_text(
    env: &impl Fn(&str) -> Option<String>,
    value: Option<String>,
    key: &str,
    default: &str,
    field: &'static str,
) -> Result<String, ConfigError> {
    let raw = value
        .or_else(|| env_text(env, key))
        .unwrap_or_else(|| default.to_string());
    validate_text(field, raw)
}

fn pick_uint<T: FromStr>(
    env: &impl Fn(&str) -> Option<String>,
    value: Option<T>,
    key: &str,
    default: T,
    field: &'static str,
) -> Result<T, ConfigError> {
    match value {
        Some(value) => Ok(value),
        None => Ok(env_uint(env, key, field)?.unwrap_or(default)),
    }
}

fn pick_models_dir(
    env: &impl Fn(&str) -> Option<String>,
    value: Option<PathBuf>,
    default: PathBuf,
) -> Result<PathBuf, ConfigError> {
    let dir = value
        .or_else(|| env_path(env, "TINYASR_MODELS_DIR"))
        .unwrap_or(default);
    if dir.as_os_str().is_empty() {
        return Err(invalid("models_dir", "must not be empty"));
    }
    Ok(dir)
}

/// Computes the default model cache directory from XDG or HOME.
pub fn default_models_dir(env_lookup: impl Fn(&str) -> Option<String>) -> PathBuf {
    if let Some(xdg) = env_text(&env_lookup, "XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("tinyasr-server").join("models");
    }
    if let Some(home) = env_text(&env_lookup, "HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("tinyasr-server")
            .join("models");
    }
    PathBuf::from(".local/share/tinyasr-server/models")
}

fn default_threads() -> usize {
    available_parallelism()
        .map(|value| value.get())
        .unwrap_or(1)
        .clamp(1, DEFAULT_MAX_THREADS)
}

fn env_text(env: &impl Fn(&str) -> Option<String>, key: &str) -> Option<String> {
    env(key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn env_path(env: &impl Fn(&str) -> Option<String>, key: &str) -> Option<PathBuf> {
    env(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn env_uint<T>(
    env: &impl Fn(&str) -> Option<String>,
    key: &str,
    field: &'static str,
) -> Result<Option<T>, ConfigError>
where
    T: FromStr,
{
    let Some(raw) = env_text(env, key) else {
        return Ok(None);
    };
    raw.parse::<T>()
        .map(Some)
        .map_err(|_| invalid(field, format!("{raw:?} is not a valid number")))
}

fn validate_text(field: &'static str, value: String) -> Result<String, ConfigError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(invalid(field, "must not be empty"));
    }
    Ok(trimmed.to_string())
}

fn validate_range(field: &'static str, value: usize, max: usize) -> Result<(), ConfigError> {
    if value == 0 || value > max {
        return Err(invalid(field, format!("must be between 1 and {max}")));
    }
    Ok(())
}

fn invalid(field: &'static str, message: impl Into<String>) -> ConfigError {
    ConfigError::Invalid {
        field,
        message: message.into(),
    }
}
