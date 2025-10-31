#!/usr/bin/env bash
set -euo pipefail

project_root="$(cd "$(dirname "$0")/.." && pwd)"
binary_name="serial-mcp-rs"
install_prefix="${INSTALL_PREFIX:-$HOME/.local}"
bin_dir="$install_prefix/bin"

echo "[serial-mcp-rs] building release binary (target: linux)"
cd "$project_root/serial-mcp-rs"
cargo build --release

mkdir -p "$bin_dir"
cp "target/release/$binary_name" "$bin_dir/"

echo "Installed $binary_name to $bin_dir"
echo
echo "Add to PATH if needed:"
echo "    export PATH=\"$bin_dir:\$PATH\""
