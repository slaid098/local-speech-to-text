# tinyasr-server

## О проекте

Локальный OpenAI-совместимый (Whisper-style) HTTP-сервер для распознавания речи TinyASR. Лицензия — [GPL-3.0-or-later](LICENSE).

## Запуск

Установите Rust 1.100.1 через rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

Соберите библиотечный крейт:

```bash
cargo build --release --locked
```

## Конфигурация

Конфигурация рантайма пока не реализована. Секреты передаются только через переменные окружения; файлы `.env` игнорируются через `.gitignore`.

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
