#!/bin/sh
set -eu
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
cargo test --locked --lib app::shell::visual_tests::render_ -- --ignored --test-threads=1
cargo test --locked --lib storage_manager::compact -- --ignored --test-threads=1
cargo test --locked --lib -- --ignored --test-threads=1 render_episode_hover render_atlas_directory render_header_transition render_atlas_membership render_cinema_audit_combined
cargo test --locked --lib -- --ignored --test-threads=1 render_recovery render_home_suggestion_titles render_stats_ring render_clean_audit render_priority render_exchange_steps render_storage_opening render_optimization_progress render_cinema_trash_flow render_reused_cover_filename render_title_transition profile_catalog_motion render_catalog_badges
cargo build --locked
