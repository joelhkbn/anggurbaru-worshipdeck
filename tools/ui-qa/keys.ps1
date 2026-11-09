param(
    [Parameter(Mandatory = $true)][string]$Keys,
    [string]$ProcessName = "worship-deck-native"
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib-window.ps1")
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UiKeysNative {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
}
"@
Add-Type -AssemblyName System.Windows.Forms

$hwnd = Get-AbwControlWindow -ProcessName $ProcessName
[UiKeysNative]::ShowWindow($hwnd, 5) | Out-Null
[UiKeysNative]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 250
[System.Windows.Forms.SendKeys]::SendWait($Keys)
Write-Output ("keys={0}" -f $Keys)
