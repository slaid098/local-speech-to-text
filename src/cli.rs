//! Command-line interface for `local-speech-to-text`.

use std::path::PathBuf;

use clap::{Args, Parser};

use crate::config::ConfigOverrides;

/// Top-level CLI arguments.
#[derive(Debug, Parser)]
#[command(
    name = "local-speech-to-text",
    version,
    about = "Local OpenAI-compatible HTTP server for TinyASR speech recognition"
)]
pub struct Cli {
    #[command(flatten)]
    pub args: CommonArgs,
}

/// Configuration flags.
#[derive(Debug, Clone, Default, Args)]
pub struct CommonArgs {
    /// Address to listen on.
    #[arg(long, env = "LOCAL_SPEECH_TO_TEXT_HOST")]
    pub host: Option<String>,
    /// TCP port to listen on.
    #[arg(long, env = "LOCAL_SPEECH_TO_TEXT_PORT")]
    pub port: Option<u16>,
    /// Directory containing cached model files.
    #[arg(long, env = "LOCAL_SPEECH_TO_TEXT_MODELS_DIR")]
    pub models_dir: Option<PathBuf>,
    /// Language pack to load.
    #[arg(long, env = "LOCAL_SPEECH_TO_TEXT_PACK")]
    pub pack: Option<String>,
    /// Default transcription language.
    #[arg(long, env = "LOCAL_SPEECH_TO_TEXT_LANGUAGE")]
    pub language: Option<String>,
    /// Number of engine worker threads.
    #[arg(long, env = "LOCAL_SPEECH_TO_TEXT_THREADS")]
    pub threads: Option<usize>,
    /// Maximum number of concurrent transcriptions.
    #[arg(long, env = "LOCAL_SPEECH_TO_TEXT_MAX_CONCURRENT")]
    pub max_concurrent: Option<usize>,
}

impl From<CommonArgs> for ConfigOverrides {
    fn from(args: CommonArgs) -> Self {
        Self {
            host: args.host,
            port: args.port,
            models_dir: args.models_dir,
            pack: args.pack,
            language: args.language,
            threads: args.threads,
            max_concurrent: args.max_concurrent,
        }
    }
}
