param([string]$ProcessName = "worship-deck-native")

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class DpiProbe {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr hWnd, uint flags);
  [DllImport("user32.dll")] public static extern bool GetMonitorInfoW(IntPtr m, ref MONITORINFO i);
  [DllImport("shcore.dll")] public static extern int GetDpiForMonitor(IntPtr m, int type, out uint x, out uint y);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct MONITORINFO { public int cbSize; public RECT rcMonitor; public RECT rcWork; public uint dwFlags; }
}
"@
[DpiProbe]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null

$p = Get-Process $ProcessName -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { Write-Output "no window"; exit 0 }
. (Join-Path $PSScriptRoot "lib-window.ps1")
$hwnd = Get-AbwWindow -ProcessName $ProcessName
if ($hwnd -eq [IntPtr]::Zero) { Write-Output "no control window"; exit 0 }

$r = New-Object DpiProbe+RECT
[DpiProbe]::GetWindowRect($hwnd, [ref]$r) | Out-Null
Write-Output ("window physical: {0},{1} .. {2},{3}  size {4}x{5}" -f $r.Left, $r.Top, $r.Right, $r.Bottom, ($r.Right - $r.Left), ($r.Bottom - $r.Top))

$m = [DpiProbe]::MonitorFromWindow($hwnd, 2)
$mi = New-Object DpiProbe+MONITORINFO
$mi.cbSize = [System.Runtime.InteropServices.Marshal]::SizeOf($mi)
[DpiProbe]::GetMonitorInfoW($m, [ref]$mi) | Out-Null
Write-Output ("monitor: {0},{1} .. {2},{3}  work: {4},{5} .. {6},{7}" -f $mi.rcMonitor.Left, $mi.rcMonitor.Top, $mi.rcMonitor.Right, $mi.rcMonitor.Bottom, $mi.rcWork.Left, $mi.rcWork.Top, $mi.rcWork.Right, $mi.rcWork.Bottom)

$x = 0; $y = 0
[void][DpiProbe]::GetDpiForMonitor($m, 0, [ref]$x, [ref]$y)
Write-Output ("dpi: {0}x{1}" -f $x, $y)
