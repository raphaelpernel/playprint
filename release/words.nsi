; What the setup would say, written in a file by a program that installs nothing and
; shows nothing: see words.test.mjs. Same pages, same language files and same order as
; in Tauri's template, whose own variables are named here.
Unicode true
SetCompressor /SOLID lzma
SilentInstall silent
RequestExecutionLevel user
!addplugindir "${PLUGINS}"
!include MUI2.nsh
!include FileFunc.nsh
!include "${HOOKS}"
Name "${PRODUCTNAME}"
BrandingText "${COPYRIGHT}"
OutFile "${OUT}"
; As Tauri writes it: it tells a test setup from the real one.
VIProductVersion "1.0.0.0"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileVersion" "1.0.0"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
; The folder of an invented pass: our first section asks for it.
InstallDir "$EXEDIR\programme"

Var InstallerArgs
Var UpdateMode
Var ReinstallPageCheck
Var ExistingVersionKind
Var Webview2DownloadResult
Var Webview2InstallExitCode

!define MUI_WELCOMEFINISHPAGE_BITMAP "${IMAGES}\side-100.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "${IMAGES}\header-100.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "${IMAGES}\header-100.bmp"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_STARTMENU Application $0
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_NOAUTOCLOSE
!define MUI_FINISHPAGE_RUN
!insertmacro NSIS_HOOK_PREFINISHPAGE
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "French"
!include "${WORDS}"

Section
  ${GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
  !insertmacro CHOOSE_WORDS
  StrCpy $ExistingVersionKind "$(older)"
  StrCpy $Webview2DownloadResult "Connection timed out"
  StrCpy $Webview2InstallExitCode 2147747856
  FileOpen $1 "$EXEDIR\words.txt" w
  FileWriteUTF16LE $1 "checked$\t$ReinstallPageCheck$\n"
  ; `FileWriteUTF16LE $1 "<name>$\t$(<name>)$\v"`, for each string of French.nsh.
  !include "${LIST}"
  FileClose $1
  ; Never written: it is only packed inside, as in a real setup.
  ${If} $1 == "never"
    WriteUninstaller "$TEMP\playprint-words\uninstall.exe"
  ${EndIf}
SectionEnd
Section Uninstall
  ; Only in the uninstaller, as on its page.
  DetailPrint "$(deleteAppData)"
SectionEnd
