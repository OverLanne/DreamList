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

## Технические прототипы P01

```sh
cargo run --locked --example editor
cargo run --locked --example native_editor
cargo run --locked --example cards
swift scripts/create_video_fixture.swift /tmp/dreamlist-video-fixture.mp4
cargo run --locked --example video
```

В окне video укажите путь к тестовому MP4. Генератор создаёт немой синтетический ролик; не передавайте ему путь оригинального медиа. Native-прототипы доступны только на macOS. Результаты и ограничения описаны в [PROTOTYPES](docs/PROTOTYPES.md).

Для проверки через app bundle: `scripts/bundle-probe.sh native_editor`. Результат лежит в `target/native_editor.app`; это тестовая, а не релизная упаковка.
