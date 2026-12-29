Unicode true
RequestExecutionLevel user
ManifestSupportedOS all
!include "MUI2.nsh"
!include "x64.nsh"
!ifndef PACKAGE_ARCH
  !error "Missing PACKAGE_ARCH"
!endif
!if "${PACKAGE_ARCH}" != "x86"
  !if "${PACKAGE_ARCH}" != "x64"
    !error "Invalid PACKAGE_ARCH"
  !endif
!endif
!ifndef PACKAGE_VERSION
  !error "Missing PACKAGE_VERSION"
!endif
!ifndef STAGE_DIR
  !error "Missing STAGE_DIR"
!endif
!ifndef OUTPUT_EXE
  !error "Missing OUTPUT_EXE"
!endif
!define PRODUCT_NAME "Anggur Baru Worship Deck C++ (${PACKAGE_ARCH})"
!define PRODUCT_DIR "$LOCALAPPDATA\Programs\Anggur Baru Worship Deck C++ ${PACKAGE_ARCH}"
!define PRODUCT_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AnggurBaruWorshipDeckCpp-${PACKAGE_ARCH}"
Name "${PRODUCT_NAME}"
OutFile "${OUTPUT_EXE}"
InstallDir "${PRODUCT_DIR}"
ShowInstDetails show
ShowUninstDetails show
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"
Function .onInit
  SetShellVarContext current
  ; A fixed C++/architecture-specific path prevents replacing the Rust build.
  StrCpy $INSTDIR "${PRODUCT_DIR}"
!if "${PACKAGE_ARCH}" == "x64"
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Paket x64 perlu Windows 64-bit. Gunakan paket x86."
    Abort
  ${EndIf}
!endif
FunctionEnd
Section "Aplikasi"
  SetOutPath "$INSTDIR"
  File "${STAGE_DIR}\WorshipDeck.exe"
  File "${STAGE_DIR}\MULAI-WORSHIP-DECK.cmd"
  File "${STAGE_DIR}\BACA-DULU.txt"
  File "${STAGE_DIR}\MANIFEST.json"
  File "${STAGE_DIR}\CHECKSUMS.txt"
  WriteUninstaller "$INSTDIR\Uninstall-WorshipDeck-Cpp.exe"
  CreateDirectory "$SMPROGRAMS\${PRODUCT_NAME}"
  CreateShortCut "$SMPROGRAMS\${PRODUCT_NAME}\${PRODUCT_NAME}.lnk" "$INSTDIR\MULAI-WORSHIP-DECK.cmd" "" "$INSTDIR\WorshipDeck.exe"
  WriteRegStr HKCU "${PRODUCT_KEY}" "DisplayName" "${PRODUCT_NAME}"
  WriteRegStr HKCU "${PRODUCT_KEY}" "DisplayVersion" "${PACKAGE_VERSION}"
  WriteRegStr HKCU "${PRODUCT_KEY}" "Publisher" "Anggur Baru"
  WriteRegStr HKCU "${PRODUCT_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${PRODUCT_KEY}" "DisplayIcon" "$INSTDIR\WorshipDeck.exe"
  WriteRegStr HKCU "${PRODUCT_KEY}" "UninstallString" '$\"$INSTDIR\Uninstall-WorshipDeck-Cpp.exe$\"'
  WriteRegDWORD HKCU "${PRODUCT_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${PRODUCT_KEY}" "NoRepair" 1
SectionEnd
Function un.onInit
  SetShellVarContext current
  StrCmp $INSTDIR "${PRODUCT_DIR}" verified
  MessageBox MB_ICONSTOP "Lokasi penghapusan bukan folder instalasi C++ paket ini."
  Abort
verified:
FunctionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\${PRODUCT_NAME}\${PRODUCT_NAME}.lnk"
  RMDir "$SMPROGRAMS\${PRODUCT_NAME}"
  Delete "$INSTDIR\WorshipDeck.exe"
  Delete "$INSTDIR\MULAI-WORSHIP-DECK.cmd"
  Delete "$INSTDIR\BACA-DULU.txt"
  Delete "$INSTDIR\MANIFEST.json"
  Delete "$INSTDIR\CHECKSUMS.txt"
  Delete "$INSTDIR\Uninstall-WorshipDeck-Cpp.exe"
  DeleteRegKey HKCU "${PRODUCT_KEY}"
  ; Never remove the C++ user profile, Rust files or arbitrary files.
  RMDir "$INSTDIR"
SectionEnd

