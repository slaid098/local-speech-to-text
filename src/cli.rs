//! Command-line interface for `tinyasr-server`.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::config::ConfigOverrides;

/// Top-level CLI arguments.
#[derive(Debug, Parser)]
#[command(
    name = "tinyasr-server",
    version,
    about = "Local OpenAI-compatible HTTP server for TinyASR speech recognition"
)]
pub struct Cli {
    #[command(flatten)]
    pub args: CommonArgs,
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Configuration flags shared by all subcommands.
#[derive(Debug, Clone, Default, Args)]
pub struct CommonArgs {
    /// Address to listen on.
    #[arg(long, global = true, env = "TINYASR_HOST")]
    pub host: Option<String>,
    /// TCP port to listen on.
    #[arg(long, global = true, env = "TINYASR_PORT")]
    pub port: Option<u16>,
    /// Directory containing cached model files.
    #[arg(long, global = true, env = "TINYASR_MODELS_DIR")]
    pub models_dir: Option<PathBuf>,
    /// Language pack to load.
    #[arg(long, global = true, env = "TINYASR_PACK")]
    pub pack: Option<String>,
    /// Default transcription language.
    #[arg(long, global = true, env = "TINYASR_LANGUAGE")]
    pub language: Option<String>,
    /// Number of engine worker threads.
    #[arg(long, global = true, env = "TINYASR_THREADS")]
    pub threads: Option<usize>,
    /// Maximum number of concurrent transcriptions.
    #[arg(long, global = true, env = "TINYASR_MAX_CONCURRENT")]
    pub max_concurrent: Option<usize>,
}

/// CLI subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Start the HTTP server (default).
    Serve,
    /// Manage cached model files.
    Models {
        #[command(subcommand)]
        command: ModelsCommand,
    },
}

/// Model management subcommands.
#[derive(Debug, Subcommand)]
pub enum ModelsCommand {
    /// Download the configured pack and VAD model files.
    Install,
    /// Print the model directory, pack and file status.
    List,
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
