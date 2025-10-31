param(
    [string]$ProjectRoot = "$PSScriptRoot/../..",
    [string]$TargetDir = "$PSScriptRoot/../../serial-mcp-rs",
    [string]$InstallDir = "$env:USERPROFILE\\.local\\bin"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Test-Path "$TargetDir/Cargo.toml")) {
    Write-Error "Could not find Cargo.toml under $TargetDir. Set -TargetDir to serial-mcp-rs folder."
    exit 1
}

Set-Location $TargetDir
Write-Host "[serial-mcp-rs] Building Windows release (MSVC toolchain)"
cargo build --release

$binary = Join-Path $TargetDir 'target\release\serial-mcp-rs.exe'
if (-not (Test-Path $binary)) {
    Write-Error "Build succeeded but serial-mcp-rs.exe not found at $binary"
    exit 1
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $binary -Destination $InstallDir -Force

Write-Host "Installed serial-mcp-rs.exe to $InstallDir"
