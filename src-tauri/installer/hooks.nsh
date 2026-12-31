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

!macro NSIS_HOOK_PREFINISHPAGE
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
        Abort "Playprint garde sa version actuelle : ce disque est peut-${U+00EA}tre plein."
      ${EndIf}
    ${EndIf}
    StrCpy $Replacing 1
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
