param(
    [Parameter(Mandatory = $true)][int]$X,
    [Parameter(Mandatory = $true)][int]$Y,
    [switch]$DoubleClick,
    [switch]$Shift,
    [switch]$Ctrl,
    [string]$ProcessName = "worship-deck-native"
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib-window.ps1")
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UiClickNative {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, IntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[UiClickNative]::SetProcessDPIAware() | Out-Null

$hwnd = Get-AbwControlWindow -ProcessName $ProcessName
[UiClickNative]::ShowWindow($hwnd, 5) | Out-Null
[UiClickNative]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 250

$rect = New-Object UiClickNative+RECT
[UiClickNative]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
$screenX = $rect.Left + $X
$screenY = $rect.Top + $Y
[UiClickNative]::SetCursorPos($screenX, $screenY) | Out-Null
Start-Sleep -Milliseconds 80

function Send-LeftClick {
    [UiClickNative]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 40
    [UiClickNative]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
}

# Modifiers must be held as real key state so winit reports them in the click.
$held = @()
if ($Shift) {
    [UiClickNative]::keybd_event(0x10, 0x2A, 0, [UIntPtr]::Zero)
    $held += 0x10
}
if ($Ctrl) {
    [UiClickNative]::keybd_event(0x11, 0x1D, 0, [UIntPtr]::Zero)
    $held += 0x11
}
if ($held.Count -gt 0) {
    Start-Sleep -Milliseconds 120
}

Send-LeftClick
if ($DoubleClick) {
    Start-Sleep -Milliseconds 80
    Send-LeftClick
}
foreach ($vk in $held) {
    [UiClickNative]::keybd_event([byte]$vk, 0, 2, [UIntPtr]::Zero)
}
Write-Output ("click=({0},{1}) screen=({2},{3}) double={4} shift={5} ctrl={6}" -f $X, $Y, $screenX, $screenY, [bool]$DoubleClick, [bool]$Shift, [bool]$Ctrl)
