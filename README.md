# DreamList

Локальное приложение для macOS на Rust + iced. Требования и порядок работ: [SPEC](docs/SPEC.md), [PLAN](docs/PLAN.md).

## Разработка

Установите Rust через rustup и инструменты командной строки Xcode. Toolchain указан в `rust-toolchain.toml`.

```sh
cargo run --locked
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo build --locked
```

Текущий этап — каркас приложения. Хранение карточек и пользовательская библиотека ещё не подключены. Проверка проводится на macOS arm64; другие платформы пока не заявлены.
