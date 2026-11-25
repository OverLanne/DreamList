#!/bin/sh
set -eu
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
cargo test --locked --lib render_visual_fixtures -- --ignored
cargo build --locked
