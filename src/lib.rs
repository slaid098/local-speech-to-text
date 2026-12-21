//! Local OpenAI-compatible HTTP server for TinyASR speech recognition.

/// Returns the crate version from `Cargo.toml`.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
