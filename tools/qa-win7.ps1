[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Exe,
    [ValidateSet('x86','x64')][string]$Arch = 'x86',
    [string[]]$AdditionalBinary = @(),
    [string]$Dumpbin
)
$ErrorActionPreference = 'Stop'

function Find-Dumpbin {
    $onPath = Get-Command dumpbin.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($onPath) { return $onPath.Source }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $vswhere -PathType Leaf) {
        $roots = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        foreach ($root in $roots) {
            $tools = Join-Path $root 'VC\Tools\MSVC'
            foreach ($toolset in (Get-ChildItem -LiteralPath $tools -Directory | Sort-Object { [version]$_.Name } -Descending)) {
                foreach ($relative in 'bin\Hostx64\x86\dumpbin.exe', 'bin\Hostx86\x86\dumpbin.exe') {
                    $candidate = Join-Path $toolset.FullName $relative
                    if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
                }
            }
        }
    }
    throw 'dumpbin.exe tidak ditemukan. Pakai Developer PowerShell atau tentukan -Dumpbin.'
}

function Get-PeInfo([string]$Path) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $reader = New-Object IO.BinaryReader($stream)
        if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5a4d) { throw "Bukan PE: $Path" }
        $stream.Position = 0x3c
        $offset = $reader.ReadUInt32()
        if ($offset -lt 64 -or [int64]$offset + 26 -gt $stream.Length) { throw "Header PE rusak: $Path" }
        $stream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x00004550) { throw "Tanda PE tidak valid: $Path" }
        $machine = $reader.ReadUInt16()
        $stream.Position = [int64]$offset + 20
        if ($reader.ReadUInt16() -lt 2) { throw "Optional header PE kosong: $Path" }
        $stream.Position = [int64]$offset + 24
        $magic = $reader.ReadUInt16()
        return @{ Machine = $machine; Magic = $magic; Bytes = $stream.Length }
    } finally { $stream.Dispose() }
}

$blockedDlls = @('combase.dll','bcryptprimitives.dll','d3d12.dll')
$blockedSymbols = @(
    'GetSystemTimePreciseAsFileTime','ProcessPrng','WaitOnAddress','WakeByAddressSingle','WakeByAddressAll',
    'GetDpiForMonitor','GetDpiForWindow','GetDpiForSystem','AdjustWindowRectExForDpi',
    'SetProcessDpiAwarenessContext','GetSystemMetricsForDpi','EnableNonClientDpiScaling',
    'GetOverlappedResultEx','GetTempPath2W','GetSystemCpuSetInformation','GetCurrentPackageFullName',
    'GetCurrentThreadStackLimits','GetThreadDescription','SetThreadDescription','GetProcessMitigationPolicy'
)
$hardBlock = $false
try {
    $dumperPath = if ($Dumpbin) { (Get-Item -LiteralPath $Dumpbin).FullName } else { Find-Dumpbin }
    $results = foreach ($path in (@($Exe) + $AdditionalBinary)) {
        $file = Get-Item -LiteralPath $path
        if ($file.PSIsContainer) { throw "Bukan berkas: $path" }
        $pe = Get-PeInfo $file.FullName
        $sha = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
        $lines = & $dumperPath /nologo /imports $file.FullName 2>&1
        if ($LASTEXITCODE -ne 0) { throw "dumpbin /imports gagal ($LASTEXITCODE): $path" }
        if ($sha -ne (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash) {
            throw "Berkas berubah selama audit: $path"
        }
        $modules = @()
        $issues = @()
        $notes = @()
        $module = ''
        $mode = 'load'
        $isX86 = $pe.Machine -eq 0x014c -and $pe.Magic -eq 0x010b
        $isX64 = $pe.Machine -eq 0x8664 -and $pe.Magic -eq 0x020b
        $matchesArch = if ($Arch -eq 'x86') { $isX86 } else { $isX64 }
        if (!$matchesArch) {
            $m = if ($Arch -eq 'x86') { 'PE32 I386' } else { 'PE32+ AMD64' }
            $issues += "Arsitektur tidak cocok: perlu $m untuk $Arch."
            $hardBlock = $true
        }
        foreach ($row in $lines) {
            $line = [string]$row
            if ($line -match '(?i)delay[- ]load imports') { $mode = 'delay'; $module = ''; continue }
            if ($line -match '^\s{4}([a-z0-9_.-]+\.dll)\s*$') {
                $module = $Matches[1].ToLowerInvariant()
                $modules += "$mode/$module"
                if ($module -in $blockedDlls -or $module -like 'api-ms-win-core-winrt-*') {
                    $issues += "$mode $module"
                    if ($mode -eq 'load') { $hardBlock = $true }
                }
                if ($module -match '^(vcruntime|msvcp|ucrtbase|api-ms-win-crt-|mfplat|mfreadwrite|mf\.dll|opengl32|dxgi|d3d11)') {
                    $notes += "$mode $module"
                }
                continue
            }
            if ($module -and $line -match '^\s+[0-9a-f]+\s+(\S+)\s*$') {
                $symbol = $Matches[1] -replace '^__imp_', '' -replace '^_', '' -replace '@[0-9]+$', ''
                if ($symbol -in $blockedSymbols) {
                    $issues += "$mode $module!$symbol"
                    if ($mode -eq 'load') { $hardBlock = $true }
                }
            }
        }
        [pscustomobject]@{
            File=$file.FullName; SHA256=$sha; Bytes=$pe.Bytes
            Machine=('0x{0:X4}' -f $pe.Machine); PeMagic=('0x{0:X4}' -f $pe.Magic)
            IsPE32I386=$isX86; IsPE32PlusAMD64=$isX64; MatchesRequestedArch=$matchesArch;
            Imports=@($modules | Sort-Object -Unique)
            KnownIssues=@($issues | Sort-Object -Unique)
            RuntimeChecks=@($notes | Sort-Object -Unique)
        }
    }
    [ordered]@{
        Audit='Static PE imports, not a Windows 7 runtime test'
        RequestedArchitecture=$Arch.ToLowerInvariant()
        AuditHost=[Environment]::OSVersion.VersionString
        AuditHostIs64Bit=[Environment]::Is64BitOperatingSystem
        Dumpbin=$dumperPath
        LoadTimeBlockerFound=$hardBlock
        Artifacts=@($results)
    } | ConvertTo-Json -Depth 5
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 2
}
if ($hardBlock) { exit 1 }
exit 0

