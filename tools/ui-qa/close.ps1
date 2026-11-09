param(
    [int]$TimeoutSeconds = 15,
    [string]$ProcessName = "worship-deck-native"
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib-window.ps1")

$process = Get-Process $ProcessName -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $process) {
    Write-Output "tidak ada proses $ProcessName."
    exit 0
}

if (-not ("AbwCloseNative" -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
public class AbwCloseNative {
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
}
"@
}
$hwnd = Get-AbwWindow -ProcessName $ProcessName
if ($hwnd -ne [IntPtr]::Zero) {
    # WM_CLOSE asks the app to shut down so settings and session data persist.
    [void][AbwCloseNative]::SendMessage($hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
}
if ($process.WaitForExit($TimeoutSeconds * 1000)) {
    Write-Output ("closed pid={0}" -f $process.Id)
    exit 0
}

Stop-Process -Id $process.Id -Force
Write-Output ("forced pid={0}" -f $process.Id)
