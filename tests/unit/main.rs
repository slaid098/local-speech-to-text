mod audio;
mod config;
mod engine;
mod models;
mod words;

#[test]
fn version_matches_cargo_manifest() {
    assert_eq!(tinyasr_server::version(), env!("CARGO_PKG_VERSION"));
}
