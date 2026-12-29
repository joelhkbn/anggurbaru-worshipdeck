param(
    [string]$Exe = ".\target\debug\worship-deck-native.exe",
    [string]$DataDir = "$env:TEMP\abw-qa",
    [string]$SeedFrom = "",
    [switch]$Fresh
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib-window.ps1")
$exePath = (Resolve-Path -LiteralPath $Exe).Path

if ($SeedFrom -and -not (Test-Path -LiteralPath $SeedFrom)) {
    throw "Folder seed tidak ditemukan: $SeedFrom"
}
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
    $hwnd = Get-AbwWindow -Title "Anggur Baru Worship Deck" -ProcessName $process.ProcessName
    if ($hwnd -ne [IntPtr]::Zero) {
        Start-Sleep -Milliseconds 750
        $process.Refresh()
        $hwnd = Get-AbwWindow -Title "Anggur Baru Worship Deck" -ProcessName $process.ProcessName
        if ($hwnd -ne [IntPtr]::Zero) {
            Write-Output ("pid={0} hwnd={1} title=[Anggur Baru Worship Deck] data={2}" -f $process.Id, $hwnd, $DataDir)
            exit 0
        }
    }
}
throw "Jendela aplikasi tidak muncul dalam 25 detik."
