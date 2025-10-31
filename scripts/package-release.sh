#!/usr/bin/env bash
set -euo pipefail

project_root="$(cd "$(dirname "$0")/.." && pwd)"
crate_dir="$project_root/serial-mcp-rs"
dist_dir="$project_root/dist"
linux_bin="$crate_dir/target/release/serial-mcp-rs"
windows_bin="$crate_dir/target/x86_64-pc-windows-gnu/release/serial-mcp-rs.exe"

mkdir -p "$dist_dir"

cd "$crate_dir"

echo "[serial-mcp-rs] ensuring linux release binary"
cargo build --release

echo "Packaging linux artifact"
linux_pkg="$dist_dir/serial-mcp-rs-linux-x86_64.tar.gz"
tar -C "target/release" -czf "$linux_pkg" serial-mcp-rs

if [[ -f "$windows_bin" ]]; then
  echo "Packaging windows artifact"
  windows_pkg="$dist_dir/serial-mcp-rs-windows-x86_64.zip"
  (cd "target/x86_64-pc-windows-gnu/release" && zip -q "$windows_pkg" serial-mcp-rs.exe)
else
  echo "[warn] windows binary not found at $windows_bin"
  echo "       build with: cargo build --release --target x86_64-pc-windows-gnu"
fi

echo "Artifacts written to $dist_dir"
