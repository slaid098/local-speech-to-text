# local-speech-to-text — профиль проекта

- Стек: Rust 1.100.1, edition 2024, lib-крейт `local_speech_to_text` + бинарь `local-speech-to-text`.
- Layout: `src/` (`config`, `cli`, `api`, `audio`, `engine`, `models`, `main`), `tests/unit`, `tests/integration`, `tests/live`, `examples/`.
- Гейт: `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `scripts/check-file-lengths.sh`, `cargo test --locked`, `cargo build --release --locked`.
- Отклонения: `audit`/`audit-gate` не поддерживает Rust; лимит файла 300 строк проверяет `scripts/check-file-lengths.sh`; лимиты функции 50 строк и вложенности 3 заданы в `clippy.toml` и `[lints.clippy]`.
- Релиз: `.github/workflows/release.yml` по тегу `v*`; live-тест только с `--ignored` на реальных моделях.
