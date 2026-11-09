param(
    [string]$Exe = ".\target\debug\worship-deck-native.exe",
    [string]$DataDir = "$env:TEMP\abw-qa",
    [string]$SeedFrom = "",
    [switch]$Fresh
)

$ErrorActionPreference = "Stop"
$exePath = (Resolve-Path -LiteralPath $Exe).Path

if ($Fresh -and (Test-Path -LiteralPath $DataDir)) {
    Remove-Item -LiteralPath $DataDir -Recurse -Force
}
if ($SeedFrom) {
    if (Test-Path -LiteralPath $DataDir) {
        Remove-Item -LiteralPath $DataDir -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
    Copy-Item -Path (Join-Path $SeedFrom "*") -Destination $DataDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
$env:ABW_DATA_DIR = $DataDir

$process = Start-Process -FilePath $exePath -PassThru
$deadline = (Get-Date).AddSeconds(25)
while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 250
    $process.Refresh()
    if ($process.HasExited) {
        throw "Aplikasi keluar saat startup (exit $($process.ExitCode))."
    }
    if ($process.MainWindowHandle -ne 0) {
        Start-Sleep -Milliseconds 750
        $process.Refresh()
        Write-Output ("pid={0} hwnd={1} title=[{2}] data={3}" -f $process.Id, $process.MainWindowHandle, $process.MainWindowTitle, $DataDir)
        exit 0
    }
}
throw "Jendela aplikasi tidak muncul dalam 25 detik."
