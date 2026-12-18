# Run after cargo build --release --locked -p worship-deck-native.
[CmdletBinding()]
param([string]$MakeNSIS = "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe")

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression.FileSystem
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $manifest = Get-Content -Raw native/Cargo.toml
    if ($manifest -notmatch '(?m)^version = "(\d+\.\d+\.\d+(?:-[a-z0-9.]+)?)"') {
        throw 'Versi aplikasi tidak ditemukan.'
    }
    $version = $Matches[1]
    $installer = Get-Content -Raw installer/worship-deck.nsi
    if (!$installer.Contains(('!define PRODUCT_VERSION "{0}"' -f $version))) {
        throw 'Versi installer berbeda dari versi aplikasi.'
    }
    $base = "Anggur-Baru-Worship-Deck_$($version)_x64"
    $setup = "installer/$base-setup.exe"
    $portable = "installer/$base-portable.zip"
    $exe = 'Anggur Baru Worship Deck.exe'
    $files = [ordered]@{
        $exe = 'target/release/worship-deck-native.exe'
        'README.md' = 'README.md'
        'PANDUAN.txt' = 'docs/PANDUAN.md'
        'CEPAT.txt' = 'docs/CEPAT.md'
    }
    foreach ($name in 'AYT.json','WEB.json','LICENSE-AYT.txt','LICENSE-WEB.txt','README.md') {
        $files["bibles/$name"] = "bibles/$name"
    }
    foreach ($name in 'Anggur_Baru_Sample.abw','sample-songs.json','sample-bible.json','README.md') {
        $files["samples/$name"] = "sample-project/$name"
    }
    foreach ($file in $files.Values) {
        if (!(Get-Item -LiteralPath $file).Length) { throw "Berkas kosong: $file" }
    }
    & $MakeNSIS /V2 installer\worship-deck.nsi
    if ($LASTEXITCODE -ne 0) { throw "NSIS gagal ($LASTEXITCODE)." }

    $zipPath = Join-Path $PWD $portable
    $temporary = "$zipPath.$([guid]::NewGuid()).tmp"
    try {
        $zip = [IO.Compression.ZipFile]::Open($temporary, 'Create')
        try {
            foreach ($item in $files.GetEnumerator()) {
                $source = (Get-Item -LiteralPath $item.Value).FullName
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $source, $item.Key)
            }
        } finally {
            $zip.Dispose()
        }
        $zip = [IO.Compression.ZipFile]::OpenRead($temporary)
        try {
            foreach ($item in $files.GetEnumerator()) {
                if ($zip.GetEntry($item.Key).Length -ne (Get-Item -LiteralPath $item.Value).Length) {
                    throw "Isi ZIP tidak sesuai: $($item.Key)"
                }
            }
        } finally {
            $zip.Dispose()
        }
        Move-Item -LiteralPath $temporary -Destination $zipPath -Force
    } finally {
        if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary }
    }
    $checksums = foreach ($file in $setup, $portable, $files[$exe]) {
        $name = if ($file -eq $files[$exe]) { $exe } else { Split-Path $file -Leaf }
        '{0}  {1}' -f (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant(), $name
    }
    Set-Content -LiteralPath CHECKSUMS.txt -Value $checksums -Encoding ascii
    $checksums
} finally {
    Pop-Location
}
