Param()
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location "$root/serial-mcp-rs"

Write-Host "[1/2] Native release build"
cargo build --release

Write-Host "[2/2] Windows x86_64 (default)"
# 已构建，产物位于 target\release\serial-mcp-rs.exe

Write-Host "Artifacts: serial-mcp-rs\\target\\release\\serial-mcp-rs.exe"

