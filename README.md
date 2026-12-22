# local-speech-to-text

## About

Local OpenAI-compatible (Whisper-style) HTTP server for TinyASR speech recognition. It exposes `POST /v1/audio/transcriptions`, `GET /v1/models` and `GET /health`, requires no API key and binds to loopback by default. Licensed under [GPL-3.0-or-later](LICENSE).

## Running

Install Rust 1.100.1 with rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

Build the release binary:

```bash
cargo build --release --locked
```

Download the model pack and VAD file (`en-ru-uk.tzf` and `silero_vad.onnx`, about 35 MB):

```bash
./target/release/tinyasr-server models install
./target/release/tinyasr-server models list
```

Start the server (defaults to `127.0.0.1:8001`):

```bash
./target/release/tinyasr-server serve
```

For a systemd user service, copy and adjust [`examples/tinyasr-server.service`](examples/tinyasr-server.service) to `~/.config/systemd/user/tinyasr-server.service`, place the binary in `~/.local/bin/`, then run:

```bash
systemctl --user daemon-reload
systemctl --user enable --now tinyasr-server.service
```

## Configuration

| Flag | Environment | Default | Description |
| --- | --- | --- | --- |
| `--host` | `TINYASR_HOST` | `127.0.0.1` | Listen address |
| `--port` | `TINYASR_PORT` | `8001` | Listen port (1-65535) |
| `--models-dir` | `TINYASR_MODELS_DIR` | `$XDG_DATA_HOME/tinyasr-server/models` or `$HOME/.local/share/tinyasr-server/models` | Model cache directory |
| `--pack` | `TINYASR_PACK` | `en-ru-uk` | Language pack name |
| `--language` | `TINYASR_LANGUAGE` | `ru` | Default transcription language |
| `--threads` | `TINYASR_THREADS` | `available_parallelism` (1-16) | Engine worker threads (1-64) |
| `--max-concurrent` | `TINYASR_MAX_CONCURRENT` | `2` | Concurrent transcriptions (1-16) |

`RUST_LOG` controls logging; the default is `info`. The server logs language, audio duration, processing time and status, never transcript text or audio.

OpenChamber setup (Voice → Server, `sttProvider=openai-compatible`):

- URL: `http://127.0.0.1:8001/v1` (`/audio/transcriptions` is appended)
- Model: `whisper` (ignored by the server)
- Language: `ru`
- Prompt: hotwords such as `OpenChamber, Kubernetes`

The server accepts any `Authorization` header, including `Bearer not-required`, and has no authentication or TLS. Do not expose the port to a public network; keep it on loopback or behind a reverse proxy.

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

The live test needs downloaded models and is skipped by default:

```bash
TINYASR_MODELS_DIR=/tmp/tinyasr-models cargo test --test live -- --ignored
```

Example transcription request:

```bash
curl -sS -X POST 'http://127.0.0.1:8001/v1/audio/transcriptions' \
  -H 'Authorization: Bearer not-required' \
  -F 'file=@sample.wav;type=audio/wav' \
  -F 'model=whisper' \
  -F 'language=ru' \
  -F 'prompt=OpenChamber, Kubernetes' \
  -F 'response_format=json'
```

Response: `{"text": "..."}`.
