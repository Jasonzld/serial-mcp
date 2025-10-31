param(
    [string[]]$ComPorts = @("COM12"),
    [int[]]$BaudRates = @(),
    [int]$StartTcpPort = 1234,
    [string]$Hub4ComDir = "D:\software\hub4com",
    [string]$TaskPrefix = "SerialBridge",
    [string]$McpName = "serial-mcp",
    [string]$McpOutput = "$env:USERPROFILE\.config\serial-mcp\serial-mcp.json",
    [switch]$SkipBuild,
    [switch]$NoTasks
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$rootDir = Split-Path -Parent $scriptDir

if (-not $SkipBuild) {
    & "$scriptDir\build-serial-mcp.ps1" -TargetDir "$rootDir\serial-mcp-rs" -InstallDir "$env:USERPROFILE\.local\bin"
}

$exePath = Join-Path $env:USERPROFILE '.local\bin\serial-mcp-rs.exe'
if (-not (Test-Path $exePath)) {
    Write-Error "serial-mcp-rs.exe not found at $exePath"
    exit 1
}

$configs = @()

for ($i = 0; $i -lt $ComPorts.Count; $i++) {
    $com = $ComPorts[$i]
    $alias = $com
    $baud = if ($BaudRates.Count -gt $i) { $BaudRates[$i] } else { if ($BaudRates.Count -gt 0) { $BaudRates[0] } else { 115200 } }
    $tcpPort = $StartTcpPort + $i

    if (-not $NoTasks) {
        $taskName = "$TaskPrefix-$alias"
        & "$scriptDir\register-serial-bridge-task.ps1" -ComPort $com -Baud $baud -TcpPort $tcpPort -TaskName $taskName -Hub4ComDir $Hub4ComDir
    }

    $configs += "alias=$alias,port=$com,baud=$baud"
}

$json = [ordered]@{
    mcpServers = @{ }
}

$json.mcpServers[$McpName] = [ordered]@{
    command = $exePath
    args    = @()
}

foreach ($c in $configs) {
    $json.mcpServers[$McpName].args += "--port-config"
    $json.mcpServers[$McpName].args += $c
}

$jsonText = $json | ConvertTo-Json -Depth 5

if ($McpOutput) {
    $dir = Split-Path -Parent $McpOutput
    if ($dir) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    Set-Content -Path $McpOutput -Value $jsonText -Encoding UTF8
    Write-Host "MCP config written to $McpOutput"
} else {
    Write-Output $jsonText
}

Write-Host "serial-mcp-rs executable: $exePath"
if (-not $NoTasks) {
    Write-Host "Registered scheduled tasks under prefix '$TaskPrefix'"
}
Write-Host "Serial ports: $($ComPorts -join ', ')"
