param(
    [Parameter(Mandatory = $true)][string]$Out,
    [int]$X = -1920,
    [int]$Y = 0,
    [int]$Width = 1920,
    [int]$Height = 1200
)

# Captures an arbitrary screen rectangle, used for audience/stage viewports that
# live on a second monitor and are therefore outside the control window.
#
# The process is made per-monitor DPI aware first: on a 125% monitor a
# system-DPI-aware process receives virtualized (0.8x) coordinates and its
# CopyFromScreen returns a stretched bitmap, which makes output viewports look
# clipped. With per-monitor awareness the rect and the pixels both match the
# real desktop.

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class AbwDpi {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
}
"@
# DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
[void][AbwDpi]::SetProcessDpiAwarenessContext([IntPtr](-4))

$bitmap = New-Object System.Drawing.Bitmap($Width, $Height)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($X, $Y, 0, 0, $bitmap.Size)
$outPath = Join-Path (Get-Location) $Out
$outDir = Split-Path $outPath -Parent
if ($outDir -and -not (Test-Path -LiteralPath $outDir)) {
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
}
$bitmap.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bitmap.Dispose()
Write-Output ("{0} ({1}x{2}) from ({3},{4})" -f $outPath, $Width, $Height, $X, $Y)
