param([ValidateSet('x64','Win32')]$Arch='x64',[string]$Target='ALL_BUILD')
$ErrorActionPreference='Stop'
$vs=& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -property installationPath
$bin=Join-Path $vs 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin'
$build="build/$Arch"
& "$bin/cmake.exe" -S . -B $build -G 'Visual Studio 17 2022' -A $Arch
if($LASTEXITCODE){exit $LASTEXITCODE}
& "$bin/cmake.exe" --build $build --config Release --parallel 4 --target $Target
if($LASTEXITCODE){exit $LASTEXITCODE}
if($Target -eq 'ALL_BUILD'){& "$bin/ctest.exe" --test-dir $build -C Release --output-on-failure;exit $LASTEXITCODE}
