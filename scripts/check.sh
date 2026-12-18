#!/bin/sh
set -eu
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
cargo test --locked --lib app::shell::visual_tests::render_ -- --ignored --test-threads=1
cargo test --locked --lib storage_manager::compact -- --ignored --test-threads=1
cargo build --locked
