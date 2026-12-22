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
    #[arg(long)]
    pub host: Option<String>,
    /// TCP port to listen on.
    #[arg(long)]
    pub port: Option<u16>,
    /// Directory containing cached model files.
    #[arg(long)]
    pub models_dir: Option<PathBuf>,
    /// Language pack to load.
    #[arg(long)]
    pub pack: Option<String>,
    /// Default transcription language.
    #[arg(long)]
    pub language: Option<String>,
    /// Number of engine worker threads.
    #[arg(long)]
    pub threads: Option<usize>,
    /// Maximum number of concurrent transcriptions.
    #[arg(long)]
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
