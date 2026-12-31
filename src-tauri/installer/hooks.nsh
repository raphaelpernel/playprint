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

!macro NSIS_HOOK_PREUNINSTALL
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
