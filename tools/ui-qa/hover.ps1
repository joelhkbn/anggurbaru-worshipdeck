param(
    [Parameter(Mandatory = $true)][int]$X,
    [Parameter(Mandatory = $true)][int]$Y,
    [string]$ProcessName = "worship-deck-native"
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib-window.ps1")
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UiHoverNative {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[UiHoverNative]::SetProcessDPIAware() | Out-Null

$hwnd = Get-AbwControlWindow -ProcessName $ProcessName
[UiHoverNative]::ShowWindow($hwnd, 5) | Out-Null
[UiHoverNative]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 200

$rect = New-Object UiHoverNative+RECT
[UiHoverNative]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
$screenX = $rect.Left + $X
$screenY = $rect.Top + $Y
[UiHoverNative]::SetCursorPos($screenX, $screenY) | Out-Null
Write-Output ("hover=({0},{1}) screen=({2},{3})" -f $X, $Y, $screenX, $screenY)
