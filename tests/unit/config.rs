use std::collections::HashMap;
use std::path::PathBuf;
use std::thread::available_parallelism;

use tinyasr_server::config::{Config, ConfigError, ConfigOverrides, default_models_dir, resolve};

fn env_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    move |key| map.get(key).cloned()
}

fn empty_env(_: &str) -> Option<String> {
    None
}

fn default_config() -> Config {
    resolve(
        ConfigOverrides::default(),
        empty_env,
        PathBuf::from("/models"),
    )
    .expect("valid defaults")
}

fn assert_invalid(result: Result<Config, ConfigError>, expected_field: &str) {
    match result.expect_err("expected validation error") {
        ConfigError::Invalid { field, .. } => assert_eq!(field, expected_field),
    }
}

#[test]
fn defaults_match_contract() {
    let config = default_config();
    let expected_threads = available_parallelism()
        .map(|value| value.get())
        .unwrap_or(1)
        .clamp(1, 16);
    assert_eq!(config.host, "127.0.0.1");
    assert_eq!(config.port, 8001);
    assert_eq!(config.models_dir, PathBuf::from("/models"));
    assert_eq!(config.pack, "en-ru-uk");
    assert_eq!(config.language, "ru");
    assert_eq!(config.threads, expected_threads);
    assert_eq!(config.max_concurrent, 2);
}

#[test]
fn env_values_override_defaults() {
    let env = env_from(&[
        ("TINYASR_HOST", "0.0.0.0"),
        ("TINYASR_PORT", "9000"),
        ("TINYASR_MODELS_DIR", "/env/models"),
        ("TINYASR_PACK", "en-ru"),
        ("TINYASR_LANGUAGE", "en"),
        ("TINYASR_THREADS", "4"),
        ("TINYASR_MAX_CONCURRENT", "3"),
    ]);
    let config = resolve(ConfigOverrides::default(), env, PathBuf::from("/models")).expect("env");
    assert_eq!(config.host, "0.0.0.0");
    assert_eq!(config.port, 9000);
    assert_eq!(config.models_dir, PathBuf::from("/env/models"));
    assert_eq!(config.pack, "en-ru");
    assert_eq!(config.language, "en");
    assert_eq!(config.threads, 4);
    assert_eq!(config.max_concurrent, 3);
}

#[test]
fn cli_overrides_take_precedence_over_env() {
    let env = env_from(&[
        ("TINYASR_HOST", "0.0.0.0"),
        ("TINYASR_PORT", "9000"),
        ("TINYASR_MODELS_DIR", "/env/models"),
        ("TINYASR_PACK", "en-ru"),
        ("TINYASR_LANGUAGE", "en"),
        ("TINYASR_THREADS", "4"),
        ("TINYASR_MAX_CONCURRENT", "3"),
    ]);
    let overrides = ConfigOverrides {
        host: Some("127.0.0.1".to_string()),
        port: Some(9100),
        models_dir: Some(PathBuf::from("/cli/models")),
        pack: Some("ru".to_string()),
        language: Some("uk".to_string()),
        threads: Some(2),
        max_concurrent: Some(8),
    };
    let config = resolve(overrides, env, PathBuf::from("/models")).expect("overrides");
    assert_eq!(config.host, "127.0.0.1");
    assert_eq!(config.port, 9100);
    assert_eq!(config.models_dir, PathBuf::from("/cli/models"));
    assert_eq!(config.pack, "ru");
    assert_eq!(config.language, "uk");
    assert_eq!(config.threads, 2);
    assert_eq!(config.max_concurrent, 8);
}

#[test]
fn rejects_empty_strings_and_port_zero() {
    let empty_host = ConfigOverrides {
        host: Some("   ".to_string()),
        ..ConfigOverrides::default()
    };
    let result = resolve(empty_host, empty_env, PathBuf::from("/models"));
    assert_invalid(result, "host");
    let empty_pack = ConfigOverrides {
        pack: Some(String::new()),
        ..ConfigOverrides::default()
    };
    let result = resolve(empty_pack, empty_env, PathBuf::from("/models"));
    assert_invalid(result, "pack");
    let empty_language = ConfigOverrides {
        language: Some(" ".to_string()),
        ..ConfigOverrides::default()
    };
    let result = resolve(empty_language, empty_env, PathBuf::from("/models"));
    assert_invalid(result, "language");
    let port_zero = ConfigOverrides {
        port: Some(0),
        ..ConfigOverrides::default()
    };
    let result = resolve(port_zero, empty_env, PathBuf::from("/models"));
    assert_invalid(result, "port");
}

#[test]
fn rejects_out_of_range_numbers() {
    for threads in [0, 65] {
        let overrides = ConfigOverrides {
            threads: Some(threads),
            ..ConfigOverrides::default()
        };
        let result = resolve(overrides, empty_env, PathBuf::from("/models"));
        assert_invalid(result, "threads");
    }
    for max_concurrent in [0, 17] {
        let overrides = ConfigOverrides {
            max_concurrent: Some(max_concurrent),
            ..ConfigOverrides::default()
        };
        let result = resolve(overrides, empty_env, PathBuf::from("/models"));
        assert_invalid(result, "max_concurrent");
    }
}

#[test]
fn rejects_invalid_env_numbers() {
    let cases = [
        ("TINYASR_PORT", "abc", "port"),
        ("TINYASR_PORT", "70000", "port"),
        ("TINYASR_THREADS", "-1", "threads"),
        ("TINYASR_MAX_CONCURRENT", "many", "max_concurrent"),
    ];
    for (key, value, field) in cases {
        let env = env_from(&[(key, value)]);
        let result = resolve(ConfigOverrides::default(), env, PathBuf::from("/models"));
        assert_invalid(result, field);
    }
}

#[test]
fn empty_env_values_are_ignored() {
    let env = env_from(&[
        ("TINYASR_HOST", ""),
        ("TINYASR_PORT", "  "),
        ("TINYASR_MODELS_DIR", ""),
    ]);
    let config = resolve(ConfigOverrides::default(), env, PathBuf::from("/models")).expect("env");
    assert_eq!(config.host, "127.0.0.1");
    assert_eq!(config.port, 8001);
    assert_eq!(config.models_dir, PathBuf::from("/models"));
}

#[test]
fn default_models_dir_uses_xdg_data_home() {
    let env = env_from(&[("XDG_DATA_HOME", "/xdg/data"), ("HOME", "/home/user")]);
    assert_eq!(
        default_models_dir(env),
        PathBuf::from("/xdg/data/tinyasr-server/models")
    );
}

#[test]
fn default_models_dir_falls_back_to_home() {
    let env = env_from(&[("HOME", "/home/user")]);
    assert_eq!(
        default_models_dir(env),
        PathBuf::from("/home/user/.local/share/tinyasr-server/models")
    );
}
