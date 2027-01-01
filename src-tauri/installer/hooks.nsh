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

; Playprint starts the setup of an update, goes on tracking, and gives it three
; handles (src/update/held.rs). Empty when the setup was started by hand.
;
; - WaitedBy, an event: set here once all that can refuse is behind, and nothing
;   was written.
; - Decision, a token that Windows gives once: Playprint takes it to authorize this
;   setup, which takes it to give up. Whoever comes second knows it, so that the
;   two sides can never decide differently.
; - Ending: that Playprint, whose end this setup waits for before it writes.
;
; Until it is authorized, a refusal is a code, which Playprint says in its own words
; (github.rs), and the setup leaves no window. After, Playprint is gone: a failure
; opens it again, and says so with NOT_INSTALLED: only then does Playprint speak of it
; (src/update/shell.rs).
Var WaitedBy
Var Decision
Var Ending
Var IsAuthorized
Var IsSealed
Var Answer
Var Program
Var Needed
Var Room
!define NO_ROOM 3
!define NOT_OURS 4
!define NOBODY_WAITS 5
!define NO_PROGRAM 6
!define NOT_CLOSED 7
!define NOT_INSTALLED "--not-installed"
; Playprint copies the player's data meanwhile, which may take long. If it dies, its
; end is seen at once.
!ifndef AUTHORIZATION_MS
  !define AUTHORIZATION_MS 600000
!endif
; Once authorized, for Playprint to end.
!ifndef CLOSING_MS
  !define CLOSING_MS 30000
!endif

; The real Playprint and the one of the tests never share a folder, whether it
; comes from an earlier installation, from /D or from the page of the folder. The
; program or the uninstaller of the other one is enough to refuse, and so is an
; uninstaller that nothing links to this product. Looked at before the first page,
; which could run that uninstaller, then before anything is written.
Var IsOfOthers
Var Uninstaller
!define MUI_CUSTOMFUNCTION_GUIINIT RefuseFolderOfOthers

; How the window looks, once it may stay: nothing below writes outside of the
; temporary folder of the setup. The words are in French.nsh, the images are drawn by
; release/images.mjs. Read docs/RELEASING.md before a new version of Tauri.
!define MUI_HEADERIMAGE_RIGHT
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.SharperImages
; Only asked when Windows forgot the language of the installation.
!define MUI_LANGDLL_WINDOWTITLE "Langue"
!define MUI_LANGDLL_INFO "Choisis une langue."
!define IMAGES "${__FILEDIR__}\images"
!define NEXT_IMAGES_DPI 120

Var Dpi
; Two sentences for the page "already installed", two for the one that installs.
Var UninstallFirst
Var InstallOver
Var Doing
Var DoingThen
Var Installed
Var IsNewer

; The configuration holds the images of 100 %. Modern UI has just put them in the
; temporary folder: those of 150 % take their place on a screen that needs them, and
; Windows stretches them to their box.
!macro SHARPER_IMAGES
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .s'
  Pop $Dpi
  ${If} $Dpi >= ${NEXT_IMAGES_DPI}
    File "/oname=$PLUGINSDIR\modern-header.bmp" "${IMAGES}\header-150.bmp"
    SetBrandingImage /IMGID=1046 /RESIZETOFIT "$PLUGINSDIR\modern-header.bmp"
    !ifndef __UNINSTALL__
      File "/oname=$PLUGINSDIR\modern-wizard.bmp" "${IMAGES}\side-150.bmp"
    !endif
  ${EndIf}
!macroend

; "Par-dessus" is only checked for a version that is known and older: for the same
; one, Tauri's second answer is to uninstall, and a newer one should stay.
!macro CHOOSE_WORDS
  StrCpy $Doing "$(ownInstalling)"
  StrCpy $DoingThen "$(ownInstallingThen)"
  ${If} $UpdateMode = 1
    StrCpy $Doing "$(ownUpdating)"
    StrCpy $DoingThen "$(ownUpdatingThen)"
  ${EndIf}
  StrCpy $UninstallFirst "$(ownUninstallUnknown)"
  StrCpy $InstallOver "$(ownOverUnknown)"
  ReadRegStr $Installed HKCU "${WINDOWSUNINSTKEY}\${PRODUCTNAME}" "DisplayVersion"
  ${If} $Installed != ""
    nsis_tauri_utils::SemverCompare "${VERSION}" $Installed
    Pop $IsNewer
    ${If} $IsNewer = 1
      StrCpy $UninstallFirst "$(ownUninstallOlder)"
      StrCpy $InstallOver "$(ownOverOlder)"
      StrCpy $ReinstallPageCheck 2
    ${EndIf}
    ${If} $IsNewer = -1
      StrCpy $UninstallFirst "$(ownUninstallNewer)"
      StrCpy $InstallOver "$(ownOverNewer)"
    ${EndIf}
  ${EndIf}
!macroend

; What Playprint gave is for this setup alone, not for a program that it starts.
!macro SEAL HANDLE
  System::Call 'kernel32::SetHandleInformation(p ${HANDLE}, i 1, i 0) i .s'
  Pop $Answer
  ${If} $Answer = 0
    StrCpy $IsSealed 0
  ${EndIf}
!macroend

!macro REFUSE_FOLDER_OF_OTHERS
  ${GetOptions} $InstallerArgs "/WAITED=" $WaitedBy
  ${GetOptions} $InstallerArgs "/DECISION=" $Decision
  ${GetOptions} $InstallerArgs "/ENDING=" $Ending
  ${If} $WaitedBy != ""
    StrCpy $IsSealed 1
    !insertmacro SEAL $WaitedBy
    !insertmacro SEAL $Decision
    !insertmacro SEAL $Ending
  ${EndIf}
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

; A setup of the tests only writes in the folder of the pass that started it, whatever
; is typed on the page of the folder: nothing would clean another one. The pass says
; which (scripts/pass.ps1) and has made it, an ordinary folder inside its own, whose
; mark names it (`Get-MarkText` in scripts/pass/place.ps1). Anything else is refused:
; started by hand, it does nothing. This is for mistakes, not for someone who forges a
; mark. The real setup holds none of this, which release/look.mjs checks.
!macro REFUSE_OUTSIDE_PASS
  !if "${PRODUCTNAME}" != "Playprint"
    StrCpy $IsOfPass 0
    ReadEnvStr $PassFolder "PLAYPRINT_TEST_FOLDER"
    ${If} $PassFolder != ""
    ${AndIf} $PassFolder == $INSTDIR
      ${GetParent} $INSTDIR $PassFolder
      StrCpy $IsOfPass 1
      !insertmacro ORDINARY_FOLDER $INSTDIR
      !insertmacro ORDINARY_FOLDER $PassFolder
      ClearErrors
      FileOpen $PassMark "$PassFolder\passage-de-test.txt" r
      !insertmacro LINE_OF_MARK "playprint-pass$\r$\n"
      !insertmacro LINE_OF_MARK "$PassFolder$\r$\n"
      !insertmacro LINE_OF_MARK "$PassFolder$\r$\n"
      ${If} ${Errors}
        StrCpy $IsOfPass 0
      ${EndIf}
      !insertmacro LINE_OF_MARK ""
      FileClose $PassMark
    ${EndIf}
    ${If} $IsOfPass = 0
      ${If} $WaitedBy == ""
        MessageBox MB_OK|MB_ICONSTOP "Cette version d'essai ne s'installe que dans le dossier de son essai. Rien n'a ${U+00E9}t${U+00E9} ${U+00E9}crit." /SD IDOK
      ${EndIf}
      SetErrorLevel ${NOT_OURS}
      Quit
    ${EndIf}
  !endif
!macroend
; There, a folder (16), and not a link to another one (1024).
!macro ORDINARY_FOLDER PATH
  System::Call 'kernel32::GetFileAttributesW(w "${PATH}") i .s'
  Pop $PassLine
  IntOp $PassLine $PassLine & 1040
  ${If} $PassLine <> 16
    StrCpy $IsOfPass 0
  ${EndIf}
!macroend
!macro LINE_OF_MARK EXPECTED
  FileReadUTF16LE $PassMark $PassLine
  ${If} $PassLine != "${EXPECTED}"
    StrCpy $IsOfPass 0
  ${EndIf}
!macroend

; "Désinstaller avant" on the page "already installed" starts the uninstaller that is
; there, from its own folder. It would take the key that holds the mark of the pass, and
; nothing could clean the next one. During a pass it does nothing: with the code 1, as
; after "Annuler", Tauri's template goes back to that page. Opened by the player, an
; uninstaller works from a copy, and goes on. The real one holds none of this.
!macro REFUSE_INSIDE_SETUP
  !if "${PRODUCTNAME}" != "Playprint"
    ${If} $EXEDIR == $INSTDIR
      MessageBox MB_OK|MB_ICONINFORMATION "Pas pendant cet essai : choisis ${U+00AB} Installer par-dessus ${U+00BB}." /SD IDOK
      SetErrorLevel 1
      Quit
    ${EndIf}
  !endif
!macroend

; Inserted once the names are known, and before every section of Tauri's template.
!macro NSIS_HOOK_PREFINISHPAGE
  !if "${PRODUCTNAME}" == "Playprint"
    !define OTHER_PRODUCT "Playprint Test"
    !define OTHER_PROGRAM "playprint-test.exe"
  !else
    !define OTHER_PRODUCT "Playprint"
    !define OTHER_PROGRAM "playprint.exe"
    Var PassFolder
    Var PassMark
    Var PassLine
    Var IsOfPass
  !endif

  ; Before the first page. The refusals first, always.
  Function RefuseFolderOfOthers
    !insertmacro REFUSE_FOLDER_OF_OTHERS
    !insertmacro REFUSE_OUTSIDE_PASS
    !insertmacro CHOOSE_WORDS
    !insertmacro SHARPER_IMAGES
  FunctionEnd
  ; Before the first page of the uninstaller.
  Function un.SharperImages
    !insertmacro REFUSE_INSIDE_SETUP
    !insertmacro SHARPER_IMAGES
  FunctionEnd

  ; Tauri keeps the page of the progress open: here it goes on to the last one.
  !undef MUI_FINISHPAGE_NOAUTOCLOSE

  ; Tauri's own sections come after: the first one that writes is not reached before
  ; Playprint authorized this setup and ended.
  Section "-OwnFolder"
    !insertmacro REFUSE_FOLDER_OF_OTHERS
    !insertmacro REFUSE_OUTSIDE_PASS
    ${If} $WaitedBy != ""
      !insertmacro ASK_PLAYPRINT
    ${EndIf}
  SectionEnd

  Function .onInstFailed
    ${If} $WaitedBy != ""
      ${If} $IsAuthorized <> 1
        ; Playprint never closed.
        Return
      ${EndIf}
    ${EndIf}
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
      nsis_tauri_utils::RunAsUser "${PROGRAM}" "${NOT_INSTALLED}"
    ${EndIf}
  FunctionEnd
!macroend

; Everything that can refuse, without writing anything: a copy of the program, and
; the new one that takes its place, need twice its size and a little more. Then
; Playprint is told, and decides.
!macro ASK_PLAYPRINT
  ClearErrors
  FileOpen $Program "${PROGRAM}" r
  ${If} ${Errors}
    SetErrorLevel ${NO_PROGRAM}
    Quit
  ${EndIf}
  FileSeek $Program 0 END $Needed
  FileClose $Program
  IntOp $Needed $Needed / 524288
  IntOp $Needed $Needed + 16
  ${GetRoot} "$INSTDIR" $Room
  ClearErrors
  ${DriveSpace} "$Room\" "/D=F /S=M" $Room
  ${IfNot} ${Errors}
    ${If} $Room < $Needed
      SetErrorLevel ${NO_ROOM}
      Quit
    ${EndIf}
  ${EndIf}
  StrCpy $Answer 0
  ${If} $IsSealed = 1
    System::Call 'kernel32::SetEvent(p $WaitedBy) i .s'
    Pop $Answer
  ${EndIf}
  ${If} $Answer = 0
    SetErrorLevel ${NOBODY_WAITS}
    Quit
  ${EndIf}
  ; Playprint takes the decision, then ends. This also ends when it dies.
  System::Call 'kernel32::WaitForSingleObject(p $Ending, i ${AUTHORIZATION_MS}) i .s'
  Pop $Answer
  System::Call 'kernel32::WaitForSingleObject(p $Decision, i 0) i .s'
  Pop $Answer
  ; 258: already taken, so by Playprint. Any other answer: this setup gives up, and
  ; Playprint cannot authorize it any more.
  ${If} $Answer <> 258
    SetErrorLevel ${NOBODY_WAITS}
    Quit
  ${EndIf}
  StrCpy $IsAuthorized 1
  System::Call 'kernel32::WaitForSingleObject(p $Ending, i ${CLOSING_MS}) i .s'
  Pop $Answer
  System::Call 'kernel32::CloseHandle(p $WaitedBy)'
  System::Call 'kernel32::CloseHandle(p $Decision)'
  System::Call 'kernel32::CloseHandle(p $Ending)'
  ${If} $Answer <> 0
    nsis_tauri_utils::RunAsUser "${PROGRAM}" "${NOT_INSTALLED}"
    SetErrorLevel ${NOT_CLOSED}
    Quit
  ${EndIf}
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
          ; Nothing was replaced: Playprint opens again without waiting for a click.
          nsis_tauri_utils::RunAsUser "${PROGRAM}" "${NOT_INSTALLED}"
          SetErrorLevel ${NO_ROOM}
          Quit
        ${EndIf}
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
  ; Nothing is left to read: the window closes by itself.
  SetAutoClose true
!macroend
