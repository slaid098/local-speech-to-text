# tinyasr-server

## About

Local OpenAI-compatible (Whisper-style) HTTP server for TinyASR speech recognition. Licensed under [GPL-3.0-or-later](LICENSE).

## Running

Install Rust 1.100.1 with rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

Build the library crate:

```bash
cargo build --release --locked
```

## Configuration

Runtime configuration is not implemented yet. Secrets are taken from environment variables only; `.env` files are ignored via `.gitignore`.

## Tests

Run the gate commands from the repository root:

```bash
source "$HOME/.cargo/env"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
scripts/check-file-lengths.sh
cargo test --locked
cargo build --release --locked
```
