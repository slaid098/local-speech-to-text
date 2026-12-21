//! Local OpenAI-compatible HTTP server for TinyASR speech recognition.

pub mod audio;
pub mod engine;
pub mod models;

/// Returns the crate version from `Cargo.toml`.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
