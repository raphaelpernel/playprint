; Tauri's uninstaller removes the startup entry (the Run value named after the
; product) unless it is told that it is an update. Two things are left to do:
;
; - remove what Windows remembers about that entry (on or off in its settings);
; - keep both when the setup of a new version runs this uninstaller by itself,
;   which it does without saying so ("Désinstaller avant d'installer").
;
; Started by the player, an uninstaller works from a copy in a temporary folder.
; Started by the setup, it stays in the folder of the app.

!define STARTUP_LIST "Software\Microsoft\Windows\CurrentVersion\Run"
!define STARTUP_APPROVED "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

Var StartupCommand

; An update started by Playprint itself must never leave the player without
; Playprint. The program is copied before it is replaced. If the setup stops
; there, that copy takes its place again, by its name alone and so whole or not at
; all, and Playprint opens: it then says that nothing was installed. If it cannot
; be put back, nothing is run, and the copy stays where it is.
;
; Playprint deletes the copy itself, once the new version has started.
;
; A power cut while the program is being written is beyond this: see
; docs/RELEASING.md. `.onInstFailed` runs when the setup is closed after a failure,
; and Tauri's template has none of its own. Tried on an invented disk by
; release/hooks.test.mjs.

!define PROGRAM "$INSTDIR\${MAINBINARYNAME}.exe"

; 1 as soon as the program may no longer be whole.
Var Replacing

; Playprint starts the setup of an update, and only closes once that setup has set
; the event of Windows named here: a setup that ends before leaves it open. Until
; then a refusal is a code, which Playprint says in its own words (github.rs), and
; the setup leaves no window. Empty when the setup was started by hand.
Var WaitedBy
Var Sign
!define NO_ROOM 3
!define NOT_OURS 4
!define NOBODY_WAITS 5

; The real Playprint and the one of the tests never share a folder, whether it
; comes from an earlier installation, from /D or from the page of the folder. The
; program or the uninstaller of the other one is enough to refuse, and so is an
; uninstaller that nothing links to this product. Looked at before the first page,
; which could run that uninstaller, then before anything is written.
Var IsOfOthers
Var Uninstaller
!define MUI_CUSTOMFUNCTION_GUIINIT RefuseFolderOfOthers

!macro REFUSE_FOLDER_OF_OTHERS
  ${GetOptions} $InstallerArgs "/WAITED=" $WaitedBy
  StrCpy $IsOfOthers 0
  ${If} ${FileExists} "$INSTDIR\${OTHER_PROGRAM}"
    StrCpy $IsOfOthers 1
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\uninstall.exe"
    ReadRegStr $Uninstaller HKCU "${WINDOWSUNINSTKEY}\${OTHER_PRODUCT}" "UninstallString"
    ${If} $Uninstaller == '"$INSTDIR\uninstall.exe"'
      StrCpy $IsOfOthers 1
    ${EndIf}
    ${IfNot} ${FileExists} "${PROGRAM}"
      ReadRegStr $Uninstaller HKCU "${WINDOWSUNINSTKEY}\${PRODUCTNAME}" "UninstallString"
      ${If} $Uninstaller != '"$INSTDIR\uninstall.exe"'
        StrCpy $IsOfOthers 1
      ${EndIf}
    ${EndIf}
  ${EndIf}
  ${If} $IsOfOthers = 1
    ${If} $WaitedBy == ""
      MessageBox MB_OK|MB_ICONSTOP "Ce dossier contient d${U+00E9}j${U+00E0} un autre programme, ${PRODUCTNAME} ne s'y installe pas. Rien n'a ${U+00E9}t${U+00E9} ${U+00E9}crit." /SD IDOK
    ${EndIf}
    SetErrorLevel ${NOT_OURS}
    Quit
  ${EndIf}
!macroend

; Inserted once the names are known, and before every section of Tauri's template.
!macro NSIS_HOOK_PREFINISHPAGE
  !if "${PRODUCTNAME}" == "Playprint"
    !define OTHER_PRODUCT "Playprint Test"
    !define OTHER_PROGRAM "playprint-test.exe"
  !else
    !define OTHER_PRODUCT "Playprint"
    !define OTHER_PROGRAM "playprint.exe"
  !endif

  Function RefuseFolderOfOthers
    !insertmacro REFUSE_FOLDER_OF_OTHERS
  FunctionEnd

  Section "-OwnFolder"
    !insertmacro REFUSE_FOLDER_OF_OTHERS
  SectionEnd

  Function .onInstFailed
    ${If} $UpdateMode = 1
      ${If} $Replacing = 1
        ClearErrors
        Delete "${PROGRAM}"
        Rename "${PROGRAM}.old" "${PROGRAM}"
        ${If} ${Errors}
          MessageBox MB_OK|MB_ICONEXCLAMATION "L'installation s'est arr${U+00EA}t${U+00E9}e, et l'ancienne version de Playprint n'a pas pu ${U+00EA}tre remise en place. Installe Playprint ${U+00E0} nouveau, sans rien d${U+00E9}sinstaller : tes heures sont intactes." /SD IDOK
          Return
        ${EndIf}
      ${EndIf}
      nsis_tauri_utils::RunAsUser "${PROGRAM}" ""
    ${EndIf}
  FunctionEnd
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; "Ignore" would end on a program that is half the old one.
  AllowSkipFiles off
  ${If} $UpdateMode = 1
    ${If} ${FileExists} "${PROGRAM}"
      Delete "${PROGRAM}.old.part"
      Delete "${PROGRAM}.old"
      ClearErrors
      CopyFiles /SILENT /FILESONLY "${PROGRAM}" "${PROGRAM}.old.part"
      ${IfNot} ${Errors}
        Rename "${PROGRAM}.old.part" "${PROGRAM}.old"
      ${EndIf}
      ${If} ${Errors}
        Delete "${PROGRAM}.old.part"
        ${If} $WaitedBy != ""
          SetErrorLevel ${NO_ROOM}
          Quit
        ${EndIf}
        Abort "Playprint garde sa version actuelle : ce disque est peut-${U+00EA}tre plein."
      ${EndIf}
    ${EndIf}
    StrCpy $Replacing 1
  ${EndIf}
  ; Everything that could refuse is behind: Playprint may close. Tauri's template
  ; waits for its end right after, then writes the new program.
  ${If} $WaitedBy != ""
    System::Call 'kernel32::OpenEventW(i 2, i 0, w "$WaitedBy") p .s'
    Pop $Sign
    ${If} $Sign = 0
      ; It gave up, or was closed: nothing changes any more.
      Delete "${PROGRAM}.old"
      SetErrorLevel ${NOBODY_WAITS}
      Quit
    ${EndIf}
    System::Call 'kernel32::SetEvent(p $Sign)'
    System::Call 'kernel32::CloseHandle(p $Sign)'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Installed by hand: nothing starts by itself, so nothing would delete it.
  ${If} $UpdateMode <> 1
    Delete "${PROGRAM}.old"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "${PROGRAM}.old"
  Delete "${PROGRAM}.old.part"
  StrCpy $StartupCommand ""
  ${If} $EXEDIR == $INSTDIR
    ReadRegStr $StartupCommand HKCU "${STARTUP_LIST}" "${PRODUCTNAME}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $EXEDIR == $INSTDIR
    ${If} $StartupCommand != ""
      WriteRegStr HKCU "${STARTUP_LIST}" "${PRODUCTNAME}" "$StartupCommand"
    ${EndIf}
  ${ElseIf} $UpdateMode <> 1
    DeleteRegValue HKCU "${STARTUP_APPROVED}" "${PRODUCTNAME}"
  ${EndIf}
!macroend
