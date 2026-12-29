[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][ValidateSet('x86','x64')][string]$Arch,
    [Parameter(Mandatory=$true)][ValidatePattern('^\d+\.\d+\.\d+(-[A-Za-z0-9]+(\.[A-Za-z0-9-]+)*)?$')][string]$Version,
    [string]$Exe, [string]$OutputDirectory,
    [ValidateSet('Both','Portable','Installer')][string]$Mode='Both',
    [string]$MakeNSIS
)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$Arch=$Arch.ToLowerInvariant()
$archDir=if($Arch -eq 'x86'){'Win32'}else{'x64'}
if(!$Exe){$Exe=Join-Path $root "build\$archDir\Release\WorshipDeck.exe"}
if(!$OutputDirectory){$OutputDirectory=Join-Path $root 'build\cpp-packages'}
$exePath=(Get-Item -LiteralPath $Exe).FullName
if([IO.Path]::GetFileName($exePath) -ine 'WorshipDeck.exe'){throw 'EXE harus bernama WorshipDeck.exe.'}
$expectedMachine=if($Arch -eq 'x86'){0x014c}else{0x8664}
$expectedMagic=if($Arch -eq 'x86'){0x010b}else{0x020b}
$stream=[IO.File]::Open($exePath,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
try {
    $reader=New-Object IO.BinaryReader($stream)
    if($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5a4d){throw 'Input bukan PE.'}
    $stream.Position=0x3c
    $offset=$reader.ReadUInt32()
    if($offset -lt 64 -or [long]$offset+26 -gt $stream.Length){throw 'Header PE terpotong.'}
    $stream.Position=$offset
    if($reader.ReadUInt32() -ne 0x00004550 -or $reader.ReadUInt16() -ne $expectedMachine){throw "Machine PE tidak cocok dengan $Arch."}
    $stream.Position=[long]$offset+20
    if($reader.ReadUInt16() -lt 2){throw 'Optional header PE tidak ada.'}
    $stream.Position=[long]$offset+24
    if($reader.ReadUInt16() -ne $expectedMagic){throw "PE magic tidak cocok dengan $Arch."}
} finally {$stream.Dispose()}
$wantZip=$Mode -in 'Portable','Both'
$wantSetup=$Mode -in 'Installer','Both'
if($wantSetup){
    if(!$MakeNSIS){
        $tool=Get-Command makensis.exe -CommandType Application -ErrorAction SilentlyContinue|Select-Object -First 1
        if($tool){$MakeNSIS=$tool.Source}
    }
    if(!$MakeNSIS){throw 'NSIS belum tersedia. Isi -MakeNSIS atau pilih -Mode Portable.'}
    $nsis=(Get-Item -LiteralPath $MakeNSIS).FullName
    $recipe=(Get-Item -LiteralPath (Join-Path $root 'installer\worship-deck-cpp.nsi')).FullName
}
$base='Worship-Deck-Cpp_{0}_{1}' -f $Version,$Arch
$zipName="$base-portable.zip"; $setupName="$base-setup.exe"; $sumName="$base-$($Mode.ToLowerInvariant())-SHA256.txt"
$target=(New-Item -ItemType Directory -Path $OutputDirectory -Force).FullName
$names=@()
if($wantZip){$names+=$zipName}
if($wantSetup){$names+=$setupName}
foreach($name in @($names)+$sumName){
    if(Test-Path -LiteralPath (Join-Path $target $name)){throw "Tidak menimpa keluaran lama: $name"}
}
$workName='.cpp-package-'+[guid]::NewGuid().ToString('n')
$work=(New-Item -ItemType Directory -Path (Join-Path $target $workName)).FullName
try{
    $stage=(New-Item -ItemType Directory -Path (Join-Path $work 'stage')).FullName
    $stagedExe=Join-Path $stage 'WorshipDeck.exe'
    $exeHash=(Get-FileHash -LiteralPath $exePath -Algorithm SHA256).Hash
    Copy-Item -LiteralPath $exePath -Destination $stagedExe
    if($exeHash -ne (Get-FileHash -LiteralPath $stagedExe -Algorithm SHA256).Hash){throw 'EXE berubah saat disalin.'}
    $launcher=@'
@echo off
setlocal DisableDelayedExpansion
if not defined LOCALAPPDATA set "LOCALAPPDATA=%USERPROFILE%\AppData\Local"
set "ABW_CPP_HOME=%LOCALAPPDATA%\Anggur Baru Worship Deck Cpp\__ARCH__"
set "APPDATA=%ABW_CPP_HOME%\Roaming"
set "LOCALAPPDATA=%ABW_CPP_HOME%\Local"
set "ABW_DATA_DIR=%ABW_CPP_HOME%\Data"
if not exist "%APPDATA%" mkdir "%APPDATA%"
if not exist "%LOCALAPPDATA%" mkdir "%LOCALAPPDATA%"
if not exist "%ABW_DATA_DIR%" mkdir "%ABW_DATA_DIR%"
if not exist "%APPDATA%" goto :bad
if not exist "%LOCALAPPDATA%" goto :bad
if not exist "%ABW_DATA_DIR%" goto :bad
if not exist "%~dp0WorshipDeck.exe" goto :bad
pushd "%~dp0" || goto :bad
"WorshipDeck.exe"
set "ABW_CPP_EXIT=%ERRORLEVEL%"
popd
if "%ABW_CPP_EXIT%"=="0" exit /b 0
echo Worship Deck berhenti dengan kode %ABW_CPP_EXIT%.
echo Folder data C++: "%ABW_DATA_DIR%"
pause
exit /b %ABW_CPP_EXIT%
:bad
echo Folder data C++ atau WorshipDeck.exe tidak tersedia.
pause
exit /b 1
'@
    $launcher=[regex]::Replace($launcher.Replace('__ARCH__',$Arch),'(?<!\r)\n',[Environment]::NewLine)
    [IO.File]::WriteAllText((Join-Path $stage 'MULAI-WORSHIP-DECK.cmd'),$launcher+[Environment]::NewLine,[Text.Encoding]::ASCII)
    @"
Anggur Baru Worship Deck C++ $Version ($Arch)

Portable: ekstrak seluruh ZIP dan klik MULAI-WORSHIP-DECK.cmd.
Setup: gunakan pintasan Anggur Baru Worship Deck C++ ($Arch).
Jangan buka EXE langsung jika ingin memakai folder profil terpisah.

Data: %LOCALAPPDATA%\Anggur Baru Worship Deck Cpp\$Arch\Data
Library lama tidak disalin otomatis. Uninstall tidak menghapus library ini.

Pembuatan paket bukan bukti dukungan Windows 7 atau kesetaraan fitur
dengan aplikasi Rust. Cek status QA sebelum pemakaian ibadah.
"@ | Set-Content -LiteralPath (Join-Path $stage 'BACA-DULU.txt') -Encoding utf8
    [ordered]@{
        product='Anggur Baru Worship Deck C++';version=$Version;architecture=$Arch;
        executable='WorshipDeck.exe';executableSHA256=$exeHash;entryPoint='MULAI-WORSHIP-DECK.cmd';
        profile=('%LOCALAPPDATA%\Anggur Baru Worship Deck Cpp\'+$Arch+'\Data');
        windows7Support='not asserted by packaging'; featureParity='not asserted by packaging'
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $stage 'MANIFEST.json') -Encoding utf8
    Get-ChildItem -LiteralPath $stage -File|Sort-Object Name|ForEach-Object{
        (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()+'  '+$_.Name
    }|Set-Content -LiteralPath (Join-Path $stage 'CHECKSUMS.txt') -Encoding ascii
    if($wantZip){
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip=Join-Path $work $zipName
        [IO.Compression.ZipFile]::CreateFromDirectory($stage,$zip,[IO.Compression.CompressionLevel]::Optimal,$false)
        $archive=[IO.Compression.ZipFile]::OpenRead($zip)
        try{
            $expected=@('BACA-DULU.txt','CHECKSUMS.txt','MANIFEST.json','MULAI-WORSHIP-DECK.cmd','WorshipDeck.exe')
            $actual=@($archive.Entries|ForEach-Object {$_.FullName})
            if($actual.Count -ne $expected.Count -or (Compare-Object $expected $actual)){throw 'Isi portable tidak cocok dengan daftar yang diizinkan.'}
            foreach($entry in $archive.Entries){
                $data=$entry.Open(); $sha=[Security.Cryptography.SHA256]::Create()
                try{$embedded=([BitConverter]::ToString($sha.ComputeHash($data))).Replace('-','')}
                finally{$sha.Dispose();$data.Dispose()}
                if($embedded -ne (Get-FileHash -LiteralPath (Join-Path $stage $entry.FullName) -Algorithm SHA256).Hash){throw "Isi ZIP berubah: $($entry.FullName)"}
            }
        }finally{$archive.Dispose()}
    }
    if($wantSetup){
        $setup=Join-Path $work $setupName
        & $nsis /V2 "/DPACKAGE_ARCH=$Arch" "/DPACKAGE_VERSION=$Version" "/DSTAGE_DIR=$stage" "/DOUTPUT_EXE=$setup" $recipe | Out-Host
        if($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $setup -PathType Leaf)){throw "NSIS gagal: $LASTEXITCODE"}
        if((Get-Item -LiteralPath $setup).Length -le 0){throw 'Setup kosong.'}
    }
    $report=foreach($name in $names){
        $source=Join-Path $work $name; $file=Get-Item -LiteralPath $source
        [pscustomobject]@{File=$name;Bytes=$file.Length;SHA256=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash}
    }
    $report|ForEach-Object{$_.SHA256.ToLowerInvariant()+'  '+$_.File}|
        Set-Content -LiteralPath (Join-Path $work $sumName) -Encoding ascii
    foreach($name in @($names)+$sumName){
        Move-Item -LiteralPath (Join-Path $work $name) -Destination (Join-Path $target $name) -ErrorAction Stop
    }
    [ordered]@{Architecture=$Arch;Version=$Version;ExecutableSHA256=$exeHash;Output=$target;Artifacts=@($report)} |
        ConvertTo-Json -Depth 4
}finally{
    if(Test-Path -LiteralPath $work -PathType Container){
        $checked=(Resolve-Path -LiteralPath $work).Path
        if($checked -eq (Join-Path $target $workName) -and $workName -match '^\.cpp-package-[0-9a-f]{32}$'){
            Remove-Item -LiteralPath $checked -Recurse -Force
        }
    }
}

