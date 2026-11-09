param(
    [Parameter(Mandatory = $true)][int]$X,
    [Parameter(Mandatory = $true)][int]$Y,
    [int]$Notches = -3,
    [string]$ProcessName = "worship-deck-native"
)

$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UiWheelNative {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, IntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[UiWheelNative]::SetProcessDPIAware() | Out-Null

. (Join-Path $PSScriptRoot "lib-window.ps1")

$hwnd = Get-AbwControlWindow -ProcessName $ProcessName
[UiWheelNative]::ShowWindow($hwnd, 5) | Out-Null
[UiWheelNative]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 200

$rect = New-Object UiWheelNative+RECT
[UiWheelNative]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
[UiWheelNative]::SetCursorPos($rect.Left + $X, $rect.Top + $Y) | Out-Null
Start-Sleep -Milliseconds 80
$delta = $Notches * 120
[UiWheelNative]::mouse_event(0x0800, 0, 0, [uint32]([int64]$delta -band 0xFFFFFFFFL), [IntPtr]::Zero)
Write-Output ("wheel=({0},{1}) notches={2}" -f $X, $Y, $Notches)
