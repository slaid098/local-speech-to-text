# tinyasr-server — профиль проекта

- Стек: Rust 1.100.1, edition 2024, lib-крейт `tinyasr_server`.
- Layout: `src/`, `tests/unit`, `tests/integration`, `tests/live`.
- Гейт: `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `scripts/check-file-lengths.sh`, `cargo test --locked`, `cargo build --release --locked`.
- Отклонения: `audit`/`audit-gate` не поддерживает Rust; лимит файла 300 строк проверяет `scripts/check-file-lengths.sh`; лимиты функции 50 строк и вложенности 3 заданы в `clippy.toml` и `[lints.clippy]`.
