# From 0.1.0 then 0.2.0 to 0.3.0 with their hours, the hidden start, the uninstallation, then
# a new installation, over an open Playprint, and the uninstallation that erases. All with the test identity and invented data.

function Copy-Fixture([string]$file) {
  Copy-Item "$PSScriptRoot\..\..\crates\playprint-core\tests\data\$file" "$data\playprint.db"
}
function Read-Settled {
  [void](Wait-For { -not (Get-Overview).detecting })
  Get-Overview
}
function Get-Ignored($overview) { ($overview.games | Where-Object ignored | ForEach-Object name) -join ', ' }

# As the player does: "Installer par-dessus", already checked, then the next pages. Leaves the new
# version open and returns it.
function Update-From([string]$setup, [string]$version, [string]$fixture, [int]$schema, [int]$games, [long]$ms) {
  Install-Setup $setup
  Check "$version est installée" ((Get-ItemProperty $entry).DisplayVersion -eq $version)
  Copy-Fixture $fixture
  $process = Open-App $installed
  $before = Read-Settled
  Check "Elle contient des jeux et des heures" ($before.games.Count -eq $games -and $before.totalMs -eq $ms) "$($before.games.Count) jeux, $($before.totalMs) ms"
  Close-App $process

  Install-WithPages $New
  $entries = Get-EntryCount
  Check 'Une seule installation, en 0.3.0' ((Get-ItemProperty $entry).DisplayVersion -eq '0.3.0' -and $entries -eq 1)
  $process = Open-App $installed
  $after = Read-Settled
  Check "De $version à 0.3.0 : mêmes heures, sessions et noms" ((Get-Kept $after) -ceq (Get-Kept $before)) "$($after.games.Count) jeux, $($after.recent.Count) sessions, $($after.totalMs) ms"
  Check 'Mêmes jeux ignorés' ((Get-Ignored $after) -ceq (Get-Ignored $before)) (Get-Ignored $after)
  Check 'Aucun premier lancement, le suivi continue' (-not $after.firstLaunch -and $after.active -and $after.status.kind -eq 'waiting' -and (Invoke-Page "document.querySelector('#nav-games') !== null")) $after.status.kind
  Check 'La base a été copiée avant de changer' (Test-Path "$data\playprint.v$schema.bak")
  Wait-Drawn
  [Guard]::Rest(300)
  Save-Window "mise-a-jour-depuis-$version"
  $process
}

function Test-Update {
  # The version some players still have, then the last one.
  $process = Update-From $Older '0.1.0' 'lot-1.db' 1 3 5444123
  Close-App $process
  Reset-Test
  $process = Update-From $Old '0.2.0' 'lot-2b.db' 3 5 15300821
  Check 'Le jeu ignoré est là' ((Get-Ignored (Get-Overview)) -ceq 'Vieux Donjon')

  # Hidden start: the command Windows would run, without ever writing it there.
  Close-App $process
  $front = [Win]::GetForegroundWindow()
  $process = Open-App $installed '--hidden' -Hidden
  [Guard]::Rest(2500)
  Check 'Démarrage masqué : aucune fenêtre, rien ne passe devant' ([Win]::Find($process.Id, $windowClass, $true) -eq [IntPtr]::Zero -and [Win]::Owner([Win]::GetForegroundWindow()) -ne $process.Id) $(if ([Win]::GetForegroundWindow() -eq $front) { 'même fenêtre devant' })
  $hidden = Get-Overview
  Check 'Le suivi tourne' ($hidden.active -and $hidden.status.kind -eq 'waiting')
  [void](Start-Build $installed)
  $script:window = Wait-For { [Win]::Find($process.Id, $windowClass, $true) }
  Check 'Un lancement normal montre cette fenêtre' ([bool]$script:window -and -not $process.HasExited)
  Close-App $process

  $hash = (Get-FileHash "$data\playprint.db").Hash
  Uninstall-App '/S'
  Check 'Désinstallée : programme et raccourcis partis' (-not (Test-Path $install) -and -not (Test-Path $entry) -and -not (Get-Shortcuts))
  Check "Rien n'a été écrit dans la liste de démarrage de Windows" (-not ((Get-TestPlaces).Lists | Where-Object { Test-Entry $_ $name }))
  Check 'Les données restent, intactes' ((Get-FileHash "$data\playprint.db").Hash -eq $hash)
  Reset-Test

  # A new player.
  Install-Setup $New
  $process = Open-App $installed
  $fresh = Get-Overview
  Check 'Nouvelle installation : le premier lancement apparaît' ($fresh.firstLaunch -eq 'welcome' -and $fresh.status.kind -eq 'inactive')
  Invoke-App 'add_game' @{ name = 'Jeu de test'; path = $game } | Out-Null
  $front = Start-Game
  Hold $front 6
  $still = Get-Overview
  Check "Rien n'est compté avant l'activation" ($still.totalMs -eq 0 -and $still.recent.Count -eq 0 -and $still.status.kind -eq 'inactive')
  Step-FirstLaunch { }
  Hold $front 6
  $counted = Get-Overview
  Check 'Après « Activer le suivi », le jeu compte' ($counted.active -and $counted.recent.Count -eq 1 -and $counted.recent[0].open)
  Close-Game

  # A setup started by hand while Playprint is open.
  # Its session ends first: what is compared below would change by itself.
  $before = Wait-For { $now = Get-Overview; if ($now.status.kind -eq 'waiting' -and -not ($now.recent | Where-Object open)) { $now } } 60
  if (-not $before) { throw 'La session du jeu de test ne s''est pas terminée.' }
  Install-Setup $New
  Check 'L''installateur ferme le Playprint qui est ouvert' $process.WaitForExit(5000)
  Close-App $process
  $process = Open-App $installed
  $after = Get-Overview
  Check 'Mêmes heures, sessions et noms' ((Get-Kept $after) -ceq (Get-Kept $before)) "$($after.totalMs) ms"
  Close-App $process

  Uninstall-App '/S', '/DELETEAPPDATA'
  Check 'Désinstallée en effaçant : les données sont parties' ([bool](Wait-For { -not (Test-Path $data) } 15))
}
