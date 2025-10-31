param(
    [string]$ComPort = "COM12",
    [int]$Baud = 115200,
    [int]$TcpPort = 1234,
    [string]$Hub4ComDir = "D:\software\hub4com",
    [switch]$IgnoreDsr = $true,
    [switch]$NoWindow = $false
)

$scriptPath = Join-Path $Hub4ComDir "com2tcp.bat"
if (-not (Test-Path $scriptPath)) {
    Write-Error "com2tcp.bat not found at $scriptPath. Set -Hub4ComDir to the hub4com folder."
    exit 1
}

$args = @("--baud", $Baud.ToString())
if ($IgnoreDsr) { $args += "--ignore-dsr" }
$args += @("\\.\$ComPort", $TcpPort.ToString())

Write-Host "Launching hub4com bridge: $ComPort -> tcp://0.0.0.0:$TcpPort (baud=$Baud)"

if ($NoWindow) {
    Start-Process -FilePath $scriptPath -ArgumentList $args -WorkingDirectory $Hub4ComDir -WindowStyle Hidden
} else {
    Start-Process -FilePath $scriptPath -ArgumentList $args -WorkingDirectory $Hub4ComDir -WindowStyle Normal
}
