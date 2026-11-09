param(
    [int]$X = 0,
    [int]$Y = 0,
    [string]$ProcessName = "worship-deck-native"
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UiMoveNative {
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
}
"@

. (Join-Path $PSScriptRoot "lib-window.ps1")

$hwnd = Get-AbwControlWindow -ProcessName $ProcessName

# SWP_NOSIZE=0x0001, SWP_NOZORDER=0x0004, SWP_NOACTIVATE=0x0010
[UiMoveNative]::SetWindowPos($hwnd, [IntPtr]::Zero, $X, $Y, 0, 0, 0x0015) | Out-Null
Write-Output ("moved to {0},{1}" -f $X, $Y)
