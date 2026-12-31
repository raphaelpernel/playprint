; The steps of installer/hooks.nsh, run by Windows on invented folders: see
; installer.test.mjs, and update/held/tests.rs for those shared with Playprint. It installs nothing and shows nothing.
Unicode true
SilentInstall silent
RequestExecutionLevel user
Name "Playprint probe"
OutFile "${OUT}"
InstallDir "$TEMP\playprint-probe"
!addplugindir "${PLUGINS}"

!include LogicLib.nsh
!include FileFunc.nsh
!include "${HOOKS}"

Var InstallerArgs
Var UpdateMode

!insertmacro NSIS_HOOK_PREFINISHPAGE

Function .onInit
  ${GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
FunctionEnd

Section Install
  SetOutPath $INSTDIR
  !insertmacro NSIS_HOOK_PREINSTALL
  FileOpen $0 "$INSTDIR\written.txt" w
  FileClose $0
  !insertmacro NSIS_HOOK_POSTINSTALL
SectionEnd
