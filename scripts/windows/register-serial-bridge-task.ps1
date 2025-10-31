param(
    [string]$ComPort = "COM12",
    [int]$Baud = 115200,
    [int]$TcpPort = 1234,
    [string]$Hub4ComDir = "D:\software\hub4com",
    [string]$TaskName = "SerialBridge-COM12",
    [switch]$RunAtLogon = $true,
    [switch]$Remove = $false
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$startScript = Join-Path $Hub4ComDir 'start-serial-bridge.ps1'

if (-not (Test-Path $startScript)) {
    $startScript = Join-Path (Split-Path -Parent $PSScriptRoot) 'windows\start-serial-bridge.ps1'
}

if (-not (Test-Path $startScript)) {
    Write-Error "Unable to locate start-serial-bridge.ps1. Specify -Hub4ComDir or place the script in scripts/windows."
    exit 1
}

$arguments = "-NoLogo -NoProfile -WindowStyle Hidden -File `"$startScript`" -ComPort $ComPort -Baud $Baud -TcpPort $TcpPort -Hub4ComDir `"$Hub4ComDir`""

if ($Remove) {
    if (Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue) {
        Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
        Write-Host "Removed scheduled task '$TaskName'"
    } else {
        Write-Host "Task '$TaskName' not found"
    }
    exit 0
}

$action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument $arguments

$triggers = @()
if ($RunAtLogon) {
    $triggers += New-ScheduledTaskTrigger -AtLogOn
}
if (-not $RunAtLogon -and $triggers.Count -eq 0) {
    $triggers += New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(1)
}

$principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest

$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Hours 12)

$task = New-ScheduledTask -Action $action -Trigger $triggers -Principal $principal -Settings $settings -Description "serial-mcp hub4com bridge for $ComPort (baud=$Baud, tcp=$TcpPort)"

Register-ScheduledTask -TaskName $TaskName -InputObject $task -Force | Out-Null

Write-Host "Scheduled task '$TaskName' created. It will launch:"
Write-Host "  powershell.exe $arguments"
