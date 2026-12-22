//! Configuration resolution from CLI, environment and defaults.

use std::path::PathBuf;

const ENV_PREFIX: &str = "LOCAL_SPEECH_TO_TEXT_";
const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8001;
const DEFAULT_PACK: &str = "en-ru-uk";
const DEFAULT_MAX_CONCURRENT: usize = 2;
const DEFAULT_MAX_THREADS: usize = 16;
const MAX_THREADS: usize = 64;
const MAX_CONCURRENT_LIMIT: usize = 16;

/// Resolved runtime configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub models_dir: PathBuf,
    pub pack: String,
    pub language: Option<String>,
    pub threads: usize,
    pub max_concurrent: usize,
}

/// Configuration values supplied by the command line.
#[derive(Debug, Clone, Default)]
pub struct ConfigOverrides {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub models_dir: Option<PathBuf>,
    pub pack: Option<String>,
    pub language: Option<String>,
    pub threads: Option<usize>,
    pub max_concurrent: Option<usize>,
}

/// Configuration validation errors.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("invalid {field}: {message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
}

fn invalid(field: &'static str, message: impl Into<String>) -> ConfigError {
    ConfigError::Invalid {
        field,
        message: message.into(),
    }
}

fn raw_env(env: &impl Fn(&str) -> Option<String>, key: &str) -> Option<String> {
    env(key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn env_value(env: &impl Fn(&str) -> Option<String>, suffix: &str) -> Option<String> {
    raw_env(env, &format!("{ENV_PREFIX}{suffix}"))
}

fn text_value(
    override_value: Option<String>,
    env: &impl Fn(&str) -> Option<String>,
    suffix: &str,
    field: &'static str,
) -> Result<Option<String>, ConfigError> {
    if let Some(value) = override_value {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(invalid(field, "must not be empty"));
        }
        return Ok(Some(trimmed));
    }
    Ok(env_value(env, suffix))
}

fn parse_number<T>(
    override_value: Option<T>,
    env: &impl Fn(&str) -> Option<String>,
    suffix: &str,
    field: &'static str,
) -> Result<Option<T>, ConfigError>
where
    T: std::str::FromStr,
{
    if override_value.is_some() {
        return Ok(override_value);
    }
    match env_value(env, suffix) {
        None => Ok(None),
        Some(raw) => raw
            .parse::<T>()
            .map(Some)
            .map_err(|_| invalid(field, format!("cannot parse {raw:?}"))),
    }
}

/// Validates a model pack name against `^[a-z0-9]+(?:-[a-z0-9]+)*$`.
pub fn is_valid_pack(pack: &str) -> bool {
    !pack.is_empty()
        && pack.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn validate_pack(pack: &str) -> Result<(), ConfigError> {
    if is_valid_pack(pack) {
        Ok(())
    } else {
        Err(invalid(
            "pack",
            format!("pack {pack:?} must match ^[a-z0-9]+(?:-[a-z0-9]+)*$"),
        ))
    }
}

fn validate_port(port: u16) -> Result<u16, ConfigError> {
    if port == 0 {
        Err(invalid("port", "port must be in 1..=65535"))
    } else {
        Ok(port)
    }
}

fn validate_threads(threads: usize) -> Result<usize, ConfigError> {
    if (1..=MAX_THREADS).contains(&threads) {
        Ok(threads)
    } else {
        Err(invalid(
            "threads",
            format!("threads must be in 1..={MAX_THREADS}"),
        ))
    }
}

fn validate_max_concurrent(value: usize) -> Result<usize, ConfigError> {
    if (1..=MAX_CONCURRENT_LIMIT).contains(&value) {
        Ok(value)
    } else {
        Err(invalid(
            "max_concurrent",
            "max_concurrent must be in 1..=16",
        ))
    }
}

fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|value| value.get())
        .unwrap_or(1)
        .clamp(1, DEFAULT_MAX_THREADS)
}

/// Resolves configuration from overrides, environment and defaults.
pub fn resolve(
    overrides: ConfigOverrides,
    env: impl Fn(&str) -> Option<String>,
    default_models_dir: PathBuf,
) -> Result<Config, ConfigError> {
    let host = text_value(overrides.host, &env, "HOST", "host")?
        .unwrap_or_else(|| DEFAULT_HOST.to_string());
    let port = parse_number(overrides.port, &env, "PORT", "port")?.unwrap_or(DEFAULT_PORT);
    let models_dir = overrides
        .models_dir
        .or_else(|| env_value(&env, "MODELS_DIR").map(PathBuf::from))
        .unwrap_or(default_models_dir);
    if models_dir.as_os_str().is_empty() {
        return Err(invalid("models_dir", "must not be empty"));
    }
    let pack = text_value(overrides.pack, &env, "PACK", "pack")?
        .unwrap_or_else(|| DEFAULT_PACK.to_string());
    validate_pack(&pack)?;
    let language = text_value(overrides.language, &env, "LANGUAGE", "language")?;
    let threads = parse_number(overrides.threads, &env, "THREADS", "threads")?
        .unwrap_or_else(default_threads);
    let max_concurrent = parse_number(
        overrides.max_concurrent,
        &env,
        "MAX_CONCURRENT",
        "max_concurrent",
    )?
    .unwrap_or(DEFAULT_MAX_CONCURRENT);
    Ok(Config {
        host,
        port: validate_port(port)?,
        models_dir,
        pack,
        language,
        threads: validate_threads(threads)?,
        max_concurrent: validate_max_concurrent(max_concurrent)?,
    })
}

/// Returns the default model cache directory.
pub fn default_models_dir(env: impl Fn(&str) -> Option<String>) -> PathBuf {
    if let Some(xdg) = raw_env(&env, "XDG_DATA_HOME").map(PathBuf::from) {
        return xdg.join("local-speech-to-text").join("models");
    }
    if let Some(home) = raw_env(&env, "HOME").map(PathBuf::from) {
        return home
            .join(".local")
            .join("share")
            .join("local-speech-to-text")
            .join("models");
    }
    PathBuf::from(".local/share/local-speech-to-text/models")
}
