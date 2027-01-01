; The steps of installer/hooks.nsh, run by Windows on invented folders: see
; installer.test.mjs, and update/held/tests.rs for those shared with Playprint.
; It installs nothing and shows nothing.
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
; What Tauri's template also gives, for the look of a window that is not here.
Var ReinstallPageCheck
!define MUI_FINISHPAGE_NOAUTOCLOSE
!define /ifndef VERSION "1.0.0"

; "/CHILD=": what the setup starts first, with all the handles that pass on. The
; window of the real setup calls this function before anything else.
; "/WINDOW" stops there, as if the first page opened. "/TYPED=" is another folder, typed
; and confirmed in that window.
Var Child
Var Typed
Section "-Child"
  Call RefuseFolderOfOthers
  ClearErrors
  ${GetOptions} $InstallerArgs "/WINDOW" $Typed
  ${IfNot} ${Errors}
    SetErrorLevel 42
    Quit
  ${EndIf}
  ${GetOptions} $InstallerArgs "/TYPED=" $Typed
  ${If} $Typed != ""
    StrCpy $INSTDIR $Typed
  ${EndIf}
  ${GetOptions} $InstallerArgs "/CHILD=" $Child
  ${If} $Child != ""
    nsExec::Exec '$Child'
    Pop $Child
    SetErrorLevel 42
    Quit
  ${EndIf}
SectionEnd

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
