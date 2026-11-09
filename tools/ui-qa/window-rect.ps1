param(
    [string]$ProcessName = "worship-deck-native"
)

# Lists every visible top-level window of the app with its physical rect.
#
# The process opts into per-monitor DPI awareness before querying, so the rects
# are true desktop pixels. Without that a window on a 125% monitor is reported
# 0.8x smaller (e.g. a fullscreen 1920x1200 audience window shows as 1536x960),
# which makes a correctly placed output look incorrectly sized.

$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class AbwWindows {
  public delegate bool Proc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
  [DllImport("user32.dll")] public static extern bool EnumWindows(Proc cb, IntPtr p);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[void][AbwWindows]::SetProcessDpiAwarenessContext([IntPtr](-4))

$pids = @(Get-Process $ProcessName -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
if ($pids.Count -eq 0) {
    throw "Proses $ProcessName tidak berjalan."
}

$script:abwRows = @()
$script:abwPids = $pids
$callback = [AbwWindows+Proc] {
    param($hWnd, $lParam)
    $owner = [uint32]0
    [void][AbwWindows]::GetWindowThreadProcessId($hWnd, [ref]$owner)
    if ($script:abwPids -notcontains [int]$owner) { return $true }
    $sb = New-Object System.Text.StringBuilder 512
    [void][AbwWindows]::GetWindowText($hWnd, $sb, 512)
    $title = $sb.ToString()
    if ($title.Length -eq 0) { return $true }
    $rect = New-Object AbwWindows+RECT
    [void][AbwWindows]::GetWindowRect($hWnd, [ref]$rect)
    $script:abwRows += [pscustomobject]@{
        Title  = $title
        Rect   = "$($rect.Left),$($rect.Top)..$($rect.Right),$($rect.Bottom)"
        Size   = "$($rect.Right - $rect.Left)x$($rect.Bottom - $rect.Top)"
        Hidden = -not [AbwWindows]::IsWindowVisible($hWnd)
    }
    return $true
}
[void][AbwWindows]::EnumWindows($callback, [IntPtr]::Zero)
$script:abwRows | Format-Table -AutoSize
