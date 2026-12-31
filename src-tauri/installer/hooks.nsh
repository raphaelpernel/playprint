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
; there, the copy goes back in its place and Playprint opens again: it then says
; that nothing was installed. `.onInstFailed` runs when the setup is closed after
; a failure, and Tauri's template has none of its own.

!macro NSIS_HOOK_PREFINISHPAGE
  Function .onInstFailed
    ${If} $UpdateMode = 1
      ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe.old"
        ClearErrors
        CopyFiles /SILENT /FILESONLY "$INSTDIR\${MAINBINARYNAME}.exe.old" "$INSTDIR\${MAINBINARYNAME}.exe"
        ${IfNot} ${Errors}
          Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
        ${EndIf}
      ${EndIf}
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
    ${EndIf}
  FunctionEnd
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; "Ignore" would end on a program that is half the old one.
  AllowSkipFiles off
  ${If} $UpdateMode = 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ClearErrors
    CopyFiles /SILENT /FILESONLY "$INSTDIR\${MAINBINARYNAME}.exe" "$INSTDIR\${MAINBINARYNAME}.exe.old"
    ${If} ${Errors}
      Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
      Abort "Playprint garde sa version actuelle : ce disque est peut-${U+00EA}tre plein."
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.old"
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
