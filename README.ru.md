# local-speech-to-text

## О проекте

Локальный OpenAI-совместимый (Whisper-style) HTTP-сервер для распознавания речи TinyASR. Предоставляет `POST /v1/audio/transcriptions`, `GET /v1/models` и `GET /health`, не требует API-ключа и по умолчанию слушает loopback. Лицензия — [GPL-3.0-or-later](LICENSE).

## Запуск

Установите Rust 1.100.1 через rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

Соберите release-бинарь:

```bash
cargo build --release --locked
```

Скачайте pack и VAD-модель (`en-ru-uk.tzf` и `silero_vad.onnx`, около 35 МБ):

```bash
./target/release/tinyasr-server models install
./target/release/tinyasr-server models list
```

Запустите сервер (по умолчанию `127.0.0.1:8001`):

```bash
./target/release/tinyasr-server serve
```

Для systemd user unit скопируйте и поправьте [`examples/tinyasr-server.service`](examples/tinyasr-server.service) в `~/.config/systemd/user/tinyasr-server.service`, положите бинарь в `~/.local/bin/`, затем выполните:

```bash
systemctl --user daemon-reload
systemctl --user enable --now tinyasr-server.service
```

## Конфигурация

| Флаг | Переменная | По умолчанию | Описание |
| --- | --- | --- | --- |
| `--host` | `TINYASR_HOST` | `127.0.0.1` | Адрес прослушивания |
| `--port` | `TINYASR_PORT` | `8001` | Порт (1-65535) |
| `--models-dir` | `TINYASR_MODELS_DIR` | `$XDG_DATA_HOME/tinyasr-server/models` или `$HOME/.local/share/tinyasr-server/models` | Каталог моделей |
| `--pack` | `TINYASR_PACK` | `en-ru-uk` | Языковой pack |
| `--language` | `TINYASR_LANGUAGE` | `ru` | Язык по умолчанию |
| `--threads` | `TINYASR_THREADS` | `available_parallelism` (1-16) | Потоки движка (1-64) |
| `--max-concurrent` | `TINYASR_MAX_CONCURRENT` | `2` | Одновременных транскрипций (1-16) |

Логирование управляется `RUST_LOG`, по умолчанию `info`. В лог пишутся язык, длительность аудио, время обработки и статус; текст транскрипта и аудио не логируются.

Настройка OpenChamber (Voice → Server, `sttProvider=openai-compatible`):

- URL: `http://127.0.0.1:8001/v1` (путь `/audio/transcriptions` добавляется сам)
- Model: `whisper` (сервером игнорируется)
- Language: `ru`
- Prompt: hotwords, например `OpenChamber, Kubernetes`

Сервер принимает любой заголовок `Authorization`, включая `Bearer not-required`, аутентификации и TLS нет. Не выставляйте порт в публичную сеть: оставляйте loopback или обратный прокси.

## Тесты

Запустите команды гейта из корня репозитория:

```bash
source "$HOME/.cargo/env"
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
scripts/check-file-lengths.sh
cargo test --locked
cargo build --release --locked
```

Live-тест требует скачанных моделей и по умолчанию пропускается:

```bash
TINYASR_MODELS_DIR=/tmp/tinyasr-models cargo test --test live -- --ignored
```

Пример запроса:

```bash
curl -sS -X POST 'http://127.0.0.1:8001/v1/audio/transcriptions' \
  -H 'Authorization: Bearer not-required' \
  -F 'file=@sample.wav;type=audio/wav' \
  -F 'model=whisper' \
  -F 'language=ru' \
  -F 'prompt=OpenChamber, Kubernetes' \
  -F 'response_format=json'
```

Ответ: `{"text": "..."}`.
