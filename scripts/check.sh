#!/bin/sh
set -eu
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
cargo test --locked --lib app::shell::visual_tests::render_ -- --ignored --test-threads=1
cargo test --locked --lib storage_manager::compact -- --ignored --test-threads=1
cargo test --locked --lib -- --ignored --test-threads=1 render_recovery render_home_suggestion_titles render_stats_ring render_clean_audit render_priority render_exchange_steps render_storage_opening render_optimization_progress render_cinema_trash_flow render_reused_cover_filename
cargo build --locked
