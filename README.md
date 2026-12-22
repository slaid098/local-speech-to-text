# local-speech-to-text

Local OpenAI-compatible speech-to-text HTTP server powered by TinyASR, with no API keys and no cloud. On CPU it runs ~20× faster than real time (60 s of speech ≈ 2.5 s on 4 threads).

![demo](assets/demo.gif)

## Quick start

```bash
curl -fsSL https://raw.githubusercontent.com/slaid098/local-speech-to-text/main/compose.yml | docker compose -f - up -d
```

Model pack `en-ru-uk` downloads automatically on first start; the server listens on `127.0.0.1:8001`. Requires Docker Compose v2. Other packs: `curl -fsSL https://raw.githubusercontent.com/slaid098/local-speech-to-text/main/compose.yml | PACK=fr-de docker compose -f - up -d` (see [packs](https://huggingface.co/TelegramMessenger/TinyASR/tree/main/models)).

## OpenChamber

In Voice → Server:
- URL: `http://127.0.0.1:8001/v1`
- Model: anything, e.g. `whisper` (ignored)
- Language: `ru` (or `en` / `uk` for the default pack; a language of the selected pack otherwise)

## API and options

`POST /v1/audio/transcriptions` (OpenAI-compatible; WAV resampled to 16 kHz mono), `GET /v1/models`, `GET /health`.

Flags: `--pack` (`en-ru-uk`), `--port` (`8001`), `--threads` (`min(CPU, 16)`, 1–64), `--max-concurrent` (`2`, 1–16).

The server listens on loopback with no auth or TLS; do not expose it publicly. License: [GPL-3.0-or-later](LICENSE).
