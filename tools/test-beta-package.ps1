$ErrorActionPreference='Stop'
$version='1.3.0-beta.1'
foreach($path in 'native/Cargo.toml','core/Cargo.toml'){
 if(!(Get-Content $path).Contains(('version = "'+$version+'"'))){throw "Wrong version in $path"}
}
$script=Get-Content tools/package.ps1 -Raw
$regex=[regex]::Match($script,"manifest -notmatch '([^']+)'").Groups[1].Value
if(!$regex -or (Get-Content native/Cargo.toml -Raw) -notmatch $regex -or $Matches[1] -ne $version){throw 'Package script cannot parse prerelease'}
$nsi=Get-Content installer/worship-deck.nsi -Raw
if(!$nsi.Contains(('!define PRODUCT_VERSION "'+$version+'"')) -or !$nsi.Contains('VIProductVersion "1.3.0.1"')){throw 'Installer mismatch'}
foreach ($shared in 'Programs\Anggur Baru Worship Deck"', 'Uninstall\AnggurBaruWorshipDeck"', 'Software\AnggurBaru\WorshipDeck"', '$SMPROGRAMS\Anggur Baru Worship Deck\', '$DESKTOP\Anggur Baru Worship Deck.lnk') {
    if ($nsi.Contains($shared)) { throw "Beta shares stable install location: $shared" }
}
