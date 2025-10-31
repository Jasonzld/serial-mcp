#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root_dir/serial-mcp-rs"

echo "[1/3] Native release build"
cargo build --release

echo "[2/3] Linux x86_64 (if toolchain installed)"
if rustup target list | grep -q 'x86_64-unknown-linux-gnu (installed)'; then
  cargo build --release --target x86_64-unknown-linux-gnu
fi

echo "[3/3] macOS aarch64 (if toolchain installed)"
if rustup target list | grep -q 'aarch64-apple-darwin (installed)'; then
  cargo build --release --target aarch64-apple-darwin
fi

echo "Artifacts in serial-mcp-rs/target/*/release/serial-mcp-rs"

