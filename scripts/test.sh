#!/bin/bash
set -euo pipefail
PROJECT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$PROJECT_DIR"
cargo test --locked --manifest-path src-tauri/Cargo.toml -p quota-core --test quota_recovery
pnpm build
cargo check --locked --manifest-path src-tauri/Cargo.toml
