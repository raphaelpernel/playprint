; Every sentence of the setup and of its uninstaller, in French, to a friend: "tu",
; never "vous". Included after NSIS's own French and instead of Tauri's. What is set
; here again replaces NSIS's sentence, and makensis says so with a warning (6030).
;
; What a page shows on one line must fit there: release/words.test.mjs measures it, and
; looks for a "vous" that would be left.

; --- Title bar, buttons
LangString MUI_BUTTONTEXT_FINISH ${LANG_FRENCH} "&Terminer"
LangString ^ClickNext ${LANG_FRENCH} "Clique sur Suivant pour continuer."
LangString ^ClickInstall ${LANG_FRENCH} "Clique sur Installer pour commencer."
LangString ^ClickUninstall ${LANG_FRENCH} "Clique sur Désinstaller pour commencer."

; --- Welcome
LangString MUI_TEXT_WELCOME_INFO_TITLE ${LANG_FRENCH} "Installer ${PRODUCTNAME}"
LangString MUI_TEXT_WELCOME_INFO_TEXT ${LANG_FRENCH} "Playprint compte ton temps de jeu et en fait tes statistiques. Tes heures restent sur ce PC.$\r$\n$\r$\nClique sur Suivant pour continuer."

; --- Already installed. `hooks.nsh` chooses the two answers: Tauri has the same
; string whether the version that is there is older or newer.
LangString alreadyInstalled ${LANG_FRENCH} "${PRODUCTNAME} est déjà là"
LangString chooseHowToInstall ${LANG_FRENCH} "Choisis comment continuer."
LangString chooseMaintenanceOption ${LANG_FRENCH} "Choisis comment continuer."
LangString older ${LANG_FRENCH} "ancienne"
LangString unknown ${LANG_FRENCH} "autre"
LangString olderOrUnknownVersionInstalled ${LANG_FRENCH} "Une $ExistingVersionKind version de ${PRODUCTNAME} est installée. Tes heures sont gardées dans les deux cas."
LangString newerVersionInstalled ${LANG_FRENCH} "Une version plus récente de ${PRODUCTNAME} est déjà installée. Il vaut mieux la garder : ferme cette fenêtre avec Annuler."
LangString uninstallBeforeInstalling ${LANG_FRENCH} "$UninstallFirst"
LangString dontUninstall ${LANG_FRENCH} "$InstallOver"
LangString dontUninstallDowngrade ${LANG_FRENCH} "$InstallOver"
LangString ownUninstallOlder ${LANG_FRENCH} "Désinstaller l'ancienne version, puis installer"
LangString ownOverOlder ${LANG_FRENCH} "Installer par-dessus (conseillé)"
LangString ownUninstallNewer ${LANG_FRENCH} "Désinstaller, puis installer l'ancienne"
LangString ownOverNewer ${LANG_FRENCH} "Installer l'ancienne par-dessus"
LangString ownUninstallUnknown ${LANG_FRENCH} "Désinstaller d'abord, puis installer"
LangString ownOverUnknown ${LANG_FRENCH} "Installer par-dessus"
LangString alreadyInstalledLong ${LANG_FRENCH} "Cette version de ${PRODUCTNAME} est déjà installée."
LangString addOrReinstall ${LANG_FRENCH} "Réinstaller"
LangString uninstallApp ${LANG_FRENCH} "Désinstaller ${PRODUCTNAME}"
LangString unableToUninstall ${LANG_FRENCH} "La désinstallation n'a pas abouti. Quitte ${PRODUCTNAME}, puis recommence."
LangString silentDowngrades ${LANG_FRENCH} "Une version plus récente de ${PRODUCTNAME} est déjà installée. Rien n'a été changé.$\n"

; --- Folder
LangString MUI_TEXT_DIRECTORY_TITLE ${LANG_FRENCH} "Où ranger ${PRODUCTNAME} ?"
LangString MUI_TEXT_DIRECTORY_SUBTITLE ${LANG_FRENCH} "Le dossier proposé convient très bien."
LangString ^DirText ${LANG_FRENCH} "${PRODUCTNAME} sera installé dans le dossier ci-dessous. Laisse-le tel quel, sauf si tu préfères un autre endroit."
LangString ^DirBrowseText ${LANG_FRENCH} "Choisis le dossier de ${PRODUCTNAME} :"

; Tauri's template holds this page and never shows it.
LangString MUI_TEXT_STARTMENU_TITLE ${LANG_FRENCH} "Menu Démarrer"
LangString MUI_TEXT_STARTMENU_SUBTITLE ${LANG_FRENCH} "Choisis le dossier des raccourcis."
LangString MUI_INNERTEXT_STARTMENU_TOP ${LANG_FRENCH} "Choisis le dossier des raccourcis, ou écris le nom d'un nouveau."

; --- Progress. Chosen in `hooks.nsh`: an installation, or an update from Playprint.
LangString MUI_TEXT_INSTALLING_TITLE ${LANG_FRENCH} "$Doing"
LangString MUI_TEXT_INSTALLING_SUBTITLE ${LANG_FRENCH} "$DoingThen"
LangString ownInstalling ${LANG_FRENCH} "Installation en cours"
LangString ownInstallingThen ${LANG_FRENCH} "Encore un instant."
LangString ownUpdating ${LANG_FRENCH} "Mise à jour en cours"
LangString ownUpdatingThen ${LANG_FRENCH} "Playprint se rouvre tout seul."
LangString ^FileError ${LANG_FRENCH} "Ce fichier n'a pas pu être écrit :$\r$\n$\r$\n$0$\r$\n$\r$\nSi Playprint est ouvert, quitte-le, puis réessaie."
LangString ^FileError_NoIgnore ${LANG_FRENCH} "Ce fichier n'a pas pu être écrit :$\r$\n$\r$\n$0$\r$\n$\r$\nSi Playprint est ouvert, quitte-le, puis réessaie. Annuler arrête tout."

; --- Playprint is open. The first one is a question, the others stand on one line.
LangString appRunningOkKill ${LANG_FRENCH} "{{product_name}} est ouvert.$\n$\nAppuie sur OK pour le fermer et continuer. Les heures déjà comptées sont gardées."
LangString appRunning ${LANG_FRENCH} "{{product_name}} est resté ouvert. Quitte-le avec son icône près de l'horloge."
LangString failedToKillApp ${LANG_FRENCH} "{{product_name}} n'a pas pu être fermé. Quitte-le, puis recommence."
LangString noPermissionToCloseApp ${LANG_FRENCH} "{{product_name}} est ouvert en administrateur. Quitte-le, puis recommence."

; --- Finish
LangString MUI_TEXT_FINISH_INFO_TITLE ${LANG_FRENCH} "C'est prêt"
LangString MUI_TEXT_FINISH_INFO_TEXT ${LANG_FRENCH} "${PRODUCTNAME} est installé. À la toute première ouverture, il te demande avant de compter quoi que ce soit."
LangString MUI_TEXT_FINISH_INFO_REBOOT ${LANG_FRENCH} "Windows doit redémarrer pour finir l'installation de ${PRODUCTNAME}. Redémarrer maintenant ?"
LangString MUI_TEXT_FINISH_REBOOTLATER ${LANG_FRENCH} "Redémarrer plus tard"
LangString MUI_TEXT_FINISH_RUN ${LANG_FRENCH} "Ouvrir ${PRODUCTNAME} maintenant"
LangString createDesktop ${LANG_FRENCH} "Ajouter un raccourci sur le bureau"

; --- Uninstaller
LangString MUI_UNTEXT_CONFIRM_TITLE ${LANG_FRENCH} "Désinstaller ${PRODUCTNAME}"
LangString MUI_UNTEXT_CONFIRM_SUBTITLE ${LANG_FRENCH} "Rien n'est effacé sans ton accord."
LangString ^UninstallingText ${LANG_FRENCH} "${PRODUCTNAME} va être retiré. Tes heures et tes réglages restent ici, pour une prochaine installation."
LangString ^UninstallingSubText ${LANG_FRENCH} "Dossier :"
LangString deleteAppData ${LANG_FRENCH} "Effacer aussi tes heures et tes réglages (définitif)"
LangString MUI_UNTEXT_UNINSTALLING_TITLE ${LANG_FRENCH} "Désinstallation en cours"
LangString MUI_UNTEXT_UNINSTALLING_SUBTITLE ${LANG_FRENCH} "Encore un instant."

; --- WebView2, a part of Windows 11 that may be missing. On one line too.
LangString webview2Downloading ${LANG_FRENCH} "Préparation d'un composant de Windows..."
LangString installingWebview2 ${LANG_FRENCH} "Préparation d'un composant de Windows..."
LangString webview2DownloadSuccess ${LANG_FRENCH} "Le composant de Windows est téléchargé."
LangString webview2InstallSuccess ${LANG_FRENCH} "Le composant de Windows est installé."
LangString webview2DownloadError ${LANG_FRENCH} "Le composant de Windows n'a pas pu être téléchargé : $Webview2DownloadResult"
LangString webview2InstallError ${LANG_FRENCH} "Le composant de Windows n'a pas pu être installé : erreur $Webview2InstallExitCode"
LangString webview2AbortError ${LANG_FRENCH} "Il manque un composant de Windows. Vérifie ta connexion, puis relance l'installation."
