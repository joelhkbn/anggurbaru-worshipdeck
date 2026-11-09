param(
    [Parameter(Mandatory = $true)][int]$X1,
    [Parameter(Mandatory = $true)][int]$Y1,
    [Parameter(Mandatory = $true)][int]$X2,
    [Parameter(Mandatory = $true)][int]$Y2,
    [string]$ProcessName = "worship-deck-native"
)

$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UiDragNative {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, IntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[UiDragNative]::SetProcessDPIAware() | Out-Null

. (Join-Path $PSScriptRoot "lib-window.ps1")

$hwnd = Get-AbwControlWindow -ProcessName $ProcessName
[UiDragNative]::ShowWindow($hwnd, 5) | Out-Null
[UiDragNative]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 200

$rect = New-Object UiDragNative+RECT
[UiDragNative]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
$sx = $rect.Left + $X1
$sy = $rect.Top + $Y1
$ex = $rect.Left + $X2
$ey = $rect.Top + $Y2

[UiDragNative]::SetCursorPos($sx, $sy) | Out-Null
Start-Sleep -Milliseconds 120
[UiDragNative]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 120
$steps = 12
for ($i = 1; $i -le $steps; $i++) {
    $mx = [int]($sx + ($ex - $sx) * $i / $steps)
    $my = [int]($sy + ($ey - $sy) * $i / $steps)
    [UiDragNative]::SetCursorPos($mx, $my) | Out-Null
    Start-Sleep -Milliseconds 25
}
Start-Sleep -Milliseconds 150
[UiDragNative]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
Write-Output ("drag=({0},{1})->({2},{3})" -f $X1, $Y1, $X2, $Y2)
