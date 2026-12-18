Unicode True
ManifestDPIAware true

!include "MUI2.nsh"
!include "FileFunc.nsh"

!define PRODUCT_NAME "Anggur Baru Worship Deck Beta"
!define PRODUCT_VERSION "1.3.0-beta.1"
!define PRODUCT_PUBLISHER "Anggur Baru"
!define PRODUCT_EXE "Anggur Baru Worship Deck.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AnggurBaruWorshipDeckBeta"

Name "${PRODUCT_NAME}"
OutFile "Anggur-Baru-Worship-Deck_${PRODUCT_VERSION}_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Anggur Baru Worship Deck Beta"
InstallDirRegKey HKCU "Software\AnggurBaru\WorshipDeckBeta" "InstallDir"
RequestExecutionLevel user

VIProductVersion "1.3.0.1"
VIAddVersionKey "ProductName" "${PRODUCT_NAME}"
VIAddVersionKey "CompanyName" "${PRODUCT_PUBLISHER}"
VIAddVersionKey "FileVersion" "${PRODUCT_VERSION}"
VIAddVersionKey "ProductVersion" "${PRODUCT_VERSION}"
VIAddVersionKey "LegalCopyright" "Original Anggur Baru Worship Deck Beta code; Bible data carries its own licenses"
VIAddVersionKey "FileDescription" "Native worship presentation application"

!define MUI_ICON "..\native\assets\app.ico"
!define MUI_UNICON "..\native\assets\app.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PRODUCT_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Jalankan Anggur Baru Worship Deck Beta"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "English"

Section "Aplikasi" SecApp
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "/oname=${PRODUCT_EXE}" "..\target\release\worship-deck-native.exe"
  File "..\README.md"
  File "/oname=PANDUAN.txt" "..\docs\PANDUAN.md"
  File "/oname=CEPAT.txt" "..\docs\CEPAT.md"
  WriteRegStr HKCU "Software\AnggurBaru\WorshipDeckBeta" "InstallDir" "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Anggur Baru Worship Deck Beta"
  CreateShortCut "$SMPROGRAMS\Anggur Baru Worship Deck Beta\Anggur Baru Worship Deck Beta.lnk" "$INSTDIR\${PRODUCT_EXE}" "" "$INSTDIR\${PRODUCT_EXE}" 0
  CreateShortCut "$SMPROGRAMS\Anggur Baru Worship Deck Beta\Uninstall.lnk" "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\Anggur Baru Worship Deck Beta\Panduan.lnk" "$INSTDIR\PANDUAN.txt"

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${PRODUCT_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${PRODUCT_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${PRODUCT_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${PRODUCT_EXE}"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Paket Alkitab" SecBibles
  SetOutPath "$INSTDIR\bibles"
  File "..\bibles\AYT.json"
  File "..\bibles\WEB.json"
  File "..\bibles\README.md"
  File "..\bibles\LICENSE-AYT.txt"
  File "..\bibles\LICENSE-WEB.txt"
SectionEnd

Section "Proyek contoh" SecSamples
  SetOutPath "$INSTDIR\samples"
  File "..\sample-project\Anggur_Baru_Sample.abw"
  File "..\sample-project\sample-songs.json"
  File "..\sample-project\sample-bible.json"
  File "..\sample-project\README.md"
SectionEnd

Section "Pintasan Desktop" SecDesktop
  CreateShortCut "$DESKTOP\Anggur Baru Worship Deck Beta.lnk" "$INSTDIR\${PRODUCT_EXE}" "" "$INSTDIR\${PRODUCT_EXE}" 0
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Anggur Baru Worship Deck Beta.lnk"
  Delete "$SMPROGRAMS\Anggur Baru Worship Deck Beta\Anggur Baru Worship Deck Beta.lnk"
  Delete "$SMPROGRAMS\Anggur Baru Worship Deck Beta\Uninstall.lnk"
  Delete "$SMPROGRAMS\Anggur Baru Worship Deck Beta\Panduan.lnk"
  RMDir "$SMPROGRAMS\Anggur Baru Worship Deck Beta"
  Delete "$INSTDIR\${PRODUCT_EXE}"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\PANDUAN.txt"
  Delete "$INSTDIR\CEPAT.txt"
  Delete "$INSTDIR\samples\Anggur_Baru_Sample.abw"
  Delete "$INSTDIR\samples\sample-songs.json"
  Delete "$INSTDIR\samples\sample-bible.json"
  Delete "$INSTDIR\samples\README.md"
  RMDir "$INSTDIR\samples"
  Delete "$INSTDIR\bibles\AYT.json"
  Delete "$INSTDIR\bibles\WEB.json"
  Delete "$INSTDIR\bibles\README.md"
  Delete "$INSTDIR\bibles\LICENSE-AYT.txt"
  Delete "$INSTDIR\bibles\LICENSE-WEB.txt"
  RMDir "$INSTDIR\bibles"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\AnggurBaru\WorshipDeckBeta"
  ; User library data under %APPDATA%\id.anggurbaru.worshipdeck is intentionally preserved.
SectionEnd
