param(
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$ProcessName = "worship-deck-native"
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib-window.ps1")
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UiCaptureNative {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
Add-Type -AssemblyName System.Drawing

[UiCaptureNative]::SetProcessDPIAware() | Out-Null
$hwnd = Get-AbwControlWindow -ProcessName $ProcessName
[UiCaptureNative]::ShowWindow($hwnd, 5) | Out-Null
[UiCaptureNative]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 600

$rect = New-Object UiCaptureNative+RECT
[UiCaptureNative]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
if ($width -le 0 -or $height -le 0) {
    throw "Ukuran jendela tidak valid."
}

$bitmap = New-Object System.Drawing.Bitmap($width, $height)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
$outPath = Join-Path (Get-Location) $Out
$outDir = Split-Path $outPath -Parent
if ($outDir -and -not (Test-Path -LiteralPath $outDir)) {
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
}
$bitmap.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bitmap.Dispose()
Write-Output ("{0} ({1}x{2}) window=({3},{4})" -f $outPath, $width, $height, $rect.Left, $rect.Top)
