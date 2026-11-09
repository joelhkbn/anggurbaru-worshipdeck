# Shared helper: locate the control window even when the audience/stage
# viewports exist. Process.MainWindowHandle points at whichever top-level
# window Windows reports first, which is not reliable once outputs open.

function Get-AbwWindow {
    param(
        [string]$Title = "Anggur Baru Worship Deck",
        [string]$ProcessName = "worship-deck-native"
    )
    if (-not ("AbwWin" -as [type])) {
        Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class AbwWin {
  public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr p);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT rect);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
    }
    $pids = @(Get-Process $ProcessName -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
    if ($pids.Count -eq 0) {
        return [IntPtr]::Zero
    }
    $script:abwFound = [IntPtr]::Zero
    $script:abwTarget = $Title
    $script:abwPids = $pids
    $callback = [AbwWin+EnumProc] {
        param($hWnd, $lParam)
        if (-not [AbwWin]::IsWindowVisible($hWnd)) { return $true }
        $owner = [uint32]0
        [void][AbwWin]::GetWindowThreadProcessId($hWnd, [ref]$owner)
        if ($script:abwPids -notcontains [int]$owner) { return $true }
        $sb = New-Object System.Text.StringBuilder 512
        [void][AbwWin]::GetWindowText($hWnd, $sb, 512)
        if ($sb.ToString() -eq $script:abwTarget) {
            $script:abwFound = $hWnd
            return $false
        }
        return $true
    }
    [void][AbwWin]::EnumWindows($callback, [IntPtr]::Zero)
    return $script:abwFound
}

function Get-AbwControlWindow {
    $hwnd = Get-AbwWindow
    if ($hwnd -eq [IntPtr]::Zero) {
        throw "Jendela kontrol Anggur Baru Worship Deck tidak ditemukan (aplikasi belum berjalan?)."
    }
    return $hwnd
}
