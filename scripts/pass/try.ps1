# The update from the app itself, 9.0.0 to 9.1.0, tried by the player in front of the
# screen: `npm run update:try`. This script prepares, says what to do and what must be
# seen, and reads the answers of the app. It never clicks: the player does. Test
# identity, invented data and stores, no cover, and a server that only this PC reaches.

$serverPort = 1431
$inappSetup = 'Playprint-9.1.0-setup'
# The app is about to hand over to its setup in another way (lot 4B). Until this try
# follows it, it does not start: remove this once it is adapted.
$waitsFor = "Cet essai attend la nouvelle façon dont Playprint passe la main à son installation (partie 4B)."

# Everything against this try. It only looks.
function Get-TryObstacles {
  $waitsFor
  if ([Console]::IsInputRedirected) { "Cet essai te pose des questions : lance-le toi-même, dans un terminal." }
  if (Test-Administrator) { "Ce terminal est ouvert en tant qu'administrateur. Relance depuis un terminal normal." }
  $busy = [Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object Port -eq $serverPort
  if ($busy) { "Le port $serverPort est déjà pris : arrête le serveur d'essai." }
  # Asked without its lock: git would otherwise write its index again.
  $root = "$PSScriptRoot\..\.."
  $now = "$(& git --no-optional-locks -C $root rev-parse HEAD)$(if (& git --no-optional-locks -C $root status --porcelain) { ' modified' })"
  Get-SourceRefusal $tryFolder $now
}
function Stop-Server { if ($script:server -and -not $script:server.HasExited) { $script:server | Stop-Process -Force; [void]$script:server.WaitForExit(5000) } }
# What it was asked is in its own file, one line each.
function Start-Server([string]$how) {
  Stop-Server
  $script:asked = "$Out\$($folders[$current])\serveur-$how.txt"
  $script:server = Start-Own node @("release/try.mjs serve $how") @{ WorkingDirectory = "$PSScriptRoot\..\.."; NoNewWindow = $true; RedirectStandardOutput = $script:asked; RedirectStandardError = "$($script:asked).erreurs" }
  if (-not (Wait-For { "$(Get-Content $script:asked -ErrorAction SilentlyContinue)" -match 'latest\.json: ' } 10)) { throw "The server of the try did not start: $how" }
}
function Get-Asked { @(Get-Content $script:asked -ErrorAction SilentlyContinue | Where-Object { $_ -match ' GET /(\S+)$' } | ForEach-Object { $Matches[1] }) }
function Get-Update { Invoke-App 'update_state' }
# This Playprint and its tracking go on, and nothing was installed.
function Test-Goes-On($process) {
  $now = Get-Overview
  -not $process.HasExited -and $now.active -and -not $now.paused -and $now.status.kind -eq 'waiting' -and
  (Get-ItemProperty $entry).DisplayVersion -eq '9.0.0' -and -not (Get-Setups) -and
  @(Get-TestApps).Count -eq 1
}
# The setup that the app started from its own temporary folder, and no other.
function Get-Setups { [Own]::Named($inappSetup) }
# Both lists of Windows, where nothing is ever written.
function Get-StartupLines { ($testPlaces.Lists | ForEach-Object { Test-Entry $_ $name }) -join ' ' }
# What an update must not change.
function Get-Everything {
  $overview = Read-Settled
  $settings = Invoke-App 'settings'
  [ordered]@{
    'heures et sessions' = Get-Kept $overview
    'jeux ignorés' = Get-Ignored $overview
    'pseudo' = "$($overview.nickname)"
    'réglages' = "$($settings.theme) $($settings.coverDownload) $((Get-Update).automatic)"
    'suivi' = "$($overview.active) $($overview.paused) $($overview.firstLaunch)"
    'démarrage' = "$(Invoke-App 'startup') $(Get-StartupLines)"
  }
}

function Test-Shown([int]$id, [string]$class) { [Win]::Find($id, $class, $true) -ne [IntPtr]::Zero }
# A key of this terminal, or nothing.
function Read-Key { if ([Console]::KeyAvailable) { [Console]::ReadKey($true) } }
# Whatever must end the try, looked at all along. Gives the key that was pressed.
function Watch-Try {
  $key = Read-Key
  if ($key -and $key.Key -eq 'C' -and $key.Modifiers -eq 'Control') { [Guard]::Halt("tu as demandé l'arrêt.") }
  if ($tryClock.Elapsed.TotalMinutes -gt 20) { [Guard]::Halt("l'essai dure depuis plus de 20 minutes.") }
  if (-not $script:looked -or $looked.Elapsed.TotalSeconds -gt 5) {
    # A launcher alone is not a game.
    $playing = (Get-Playing) -replace '^launcher$', 'nobody'
    $why = @(Get-Refusals $playing ([Win]::FullScreen()) $quietSeconds (Get-PlayerProcesses))
    if ($why) { [Guard]::Halt($why[0]) }
    $script:looked = [Diagnostics.Stopwatch]::StartNew()
  }
  $key
}
function Write-Step([string]$do, [string]$see) {
  Write-Line "`r`n$((++$script:step)). $do"
  Write-Line "   Tu dois voir : $see"
}
# Until it is so. N, and it is not: nothing is returned.
function Wait-Try([scriptblock]$done) {
  Write-Host "   (J'attends. Appuie sur N ici si ça ne se passe pas comme ça.)"
  while ($true) {
    $key = Watch-Try
    if ($key -and $key.Key -eq 'N') { return }
    if ($process.HasExited) { throw "Playprint Test s'est fermé." }
    $value = & $done
    if ($value) { return $value }
    [Guard]::Rest(300)
  }
}
function Confirm-Seen([string]$what) {
  # Not a key of before the question.
  while (Watch-Try) { }
  Write-Host "   C'est bien ce que tu vois ? Entrée pour oui, N pour non."
  while ($true) {
    $key = Watch-Try
    if ($key -and $key.Key -in 'Enter', 'N') { Check $what ($key.Key -eq 'Enter'); return }
    [Guard]::Rest(50)
  }
}
# "Vérifier maintenant", up to the offer of this server and not of the one before.
function Wait-Offer { Wait-Try { $now = Get-Update; (Get-Asked) -contains 'latest.json' -and -not $now.checking -and $now.phase.kind -eq 'available' } }
# "Mettre à jour", up to this reason why not.
function Wait-Refusal([string]$what, [string]$expected) {
  $said = Wait-Try { $now = Get-Update; if ($now.failure -match $expected -and $now.phase.kind -in 'available', 'ready') { $now.failure } }
  Check $what ([bool]$said) $said
}

# 9.0.0 in the folder of this try, opened with settings of its own.
function Open-Try {
  # Again, right before the first setup runs.
  $why = Get-SourceRefusal $tryFolder "$(& git -C "$PSScriptRoot\..\.." rev-parse HEAD)"
  if ($why) { throw $why }
  Use-InventedData
  $code = Invoke-Quietly $tryOld @('/S', '/NS', "/D=$install")
  [Own]::Installing = $false
  if ($code -or -not (Test-Path $installed) -or (Get-ItemProperty $entry).UninstallString -cne "`"$install\uninstall.exe`"") { throw "La 9.0.0 n'est pas là où elle doit être : code $code" }
  $script:process = Open-App $installed
  Invoke-App 'set_cover_download' @{ allowed = $false } | Out-Null
  Invoke-App 'set_update_check' @{ automatic = $false } | Out-Null
  Invoke-App 'set_nickname' @{ name = 'Essai' } | Out-Null
  Invoke-App 'set_theme' @{ theme = 'dark' } | Out-Null
  Invoke-App 'add_game' @{ name = 'Jeu de test'; path = $game } | Out-Null
}
function Test-Try {
  $script:tryClock = [Diagnostics.Stopwatch]::StartNew()
  $script:step = 0
  # A setup that the app has started is left to finish, even after a stop.
  try { Test-TrySteps } finally { [Own]::Installing = $true; Stop-Server }
}
function Test-TrySteps {
  Write-Line "Je prépare Playprint Test 9.0.0, avec des données inventées. Une minute au plus."
  Open-Try
  Start-Server 'ok'
  Write-Line 'Tout se passe dans la fenêtre de Playprint Test. Laisse ce terminal visible à côté.'

  Write-Step 'Va dans « Réglages », puis « Mises à jour », et clique sur « Vérifier maintenant ».' '« Playprint 9.1.0 est disponible », avec deux nouveautés.'
  Check 'La 9.1.0 est proposée' ([bool](Wait-Offer))
  Confirm-Seen 'Tu as vu la proposition'

  Write-Step 'Une petite fenêtre vide vient de s''ouvrir : elle joue le rôle d''un jeu. Laisse-la ouverte, reviens dans Playprint Test et clique sur « Mettre à jour ».' 'un refus, qui dit de fermer « Jeu de test ».'
  [void](Start-Game)
  Wait-Refusal 'Refusée pendant un jeu, avec son nom' '^Jeu de test '
  Check 'Rien n''est téléchargé pour autant' ((Get-Asked) -notcontains 'setup.exe')
  Confirm-Seen 'Tu as vu ce refus'
  Close-Game
  [void](Wait-For { (Get-Overview).status.kind -eq 'waiting' })

  Start-Server 'forged'
  Write-Step 'J''ai fermé cette fenêtre. Clique encore sur « Mettre à jour » : le fichier envoyé est faux.' '« Le fichier reçu n''est pas une version authentique de Playprint. »'
  Wait-Refusal 'Un fichier falsifié est refusé' "n'est pas une version authentique"
  Check 'Playprint continue, en 9.0.0' (Test-Goes-On $process)
  Confirm-Seen 'Tu as vu ce refus'

  Start-Server 'early'
  Write-Step 'Clique sur « Vérifier maintenant », puis sur « Mettre à jour » : cette installation meurt tout de suite.' '« L''installation s''est arrêtée avant de commencer. » Playprint Test reste ouvert.'
  Wait-Refusal 'Une installation qui meurt tout de suite est annoncée' "s'est arrêtée avant de commencer"
  Check 'Playprint ne s''est pas fermé, et le suivi continue' (Test-Goes-On $process)
  Confirm-Seen 'Tu as vu ce message'

  Start-Server 'ok'
  Write-Step 'Cette fois, la vraie. Clique d''abord sur « Vérifier maintenant », et attends la suite ici.' '« Playprint 9.1.0 est disponible ».'
  if (-not (Wait-Offer)) { throw 'La 9.1.0 n''est pas proposée.' }
  $before = Get-Everything
  $old = $process.Id
  Write-Step 'Clique sur « Mettre à jour », puis ne touche plus à rien.' 'Playprint Test se ferme, une petite fenêtre avance toute seule, puis il se rouvre.'
  $seen = Watch-Replacement $old {
    [void](Watch-Try)
    $shown = @(Get-Setups | Where-Object { Test-Shown $_ '#32770' })
    @{ Apps = @(Get-TestApps | ForEach-Object Id); Setup = [bool]$shown }
  } 300
  Check 'Playprint se ferme, puis se rouvre tout seul' ($seen.Closed -and $seen.Next)
  Check "La fenêtre d'installation se montre" $seen.Setup
  Check 'Jamais deux Playprint à la fois' ($seen.Most -eq 1) "$($seen.Most) au plus"
  if (-not $seen.Next) { throw "Playprint Test ne s'est pas rouvert." }

  $script:process = Get-Process -Id $seen.Next
  $null = $process.Handle
  Check 'C''est bien celui de cet essai, au même endroit' ($process.Path -eq $installed)
  Check 'Sa fenêtre est visible' ([bool](Wait-For { Test-Shown $process.Id $windowClass } 15))
  $after = Get-Everything
  $outcome = (Get-Update).outcome
  Check 'C''est la 9.1.0, et elle le dit' ((Invoke-App 'settings').version -eq '9.1.0' -and (Get-ItemProperty $entry).DisplayVersion -eq '9.1.0' -and $outcome.kind -eq 'updated' -and $outcome.version -eq '9.1.0')
  foreach ($what in $before.Keys) { Check "Pareil qu'avant : $what" ($before[$what] -ceq $after[$what]) }
  Check 'Une seule installation, sans reste de l''ancienne' ((Get-EntryCount) -eq 1 -and -not (Test-Path "$installed.old") -and -not (Test-Path "$installed.old.part"))
  Write-Step 'Regarde Playprint Test.' '« Playprint est à jour : version 9.1.0 », les mêmes heures, et une seule icône près de l''horloge.'
  Confirm-Seen 'Tu as vu Playprint à jour'
  Write-Line "`r`nC'est fini, merci. Je ferme Playprint Test et je range."
}
