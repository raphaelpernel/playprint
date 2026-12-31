# An update from the app itself, 9.0.0 to 9.1.0, with the test identity, invented
# data and stores, no cover downloaded, and a server that only this PC can reach.
# First what must be refused: a game that is open, a file that is not authentic, a
# setup that dies at once. Then the real one: the app closes, the setup shows its
# window, the app opens again.

$serverPort = 1431
$inappSetup = 'Playprint-9.1.0-setup'
# The app is about to hand over to its setup in another way (lot 4B). Until this
# block follows it, it does not start: remove this once it is adapted.
$waitsFor = "Ce bloc attend la nouvelle façon dont Playprint passe la main à son installation (partie 4B) : il n'est pas encore adapté."

# Everything against this block. It only looks.
function Get-InappObstacles {
  $waitsFor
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
  [Guard]::Check()
  $script:asked = "$Out\$($folders[$current])\serveur-$how.txt"
  $script:server = Start-Process node "release/try.mjs serve $how" -WorkingDirectory "$PSScriptRoot\..\.." -NoNewWindow -PassThru -RedirectStandardOutput $script:asked -RedirectStandardError "$($script:asked).erreurs"
  $null = $script:server.Handle
  if (-not (Wait-For { "$(Get-Content $script:asked -ErrorAction SilentlyContinue)" -match 'latest\.json: ' } 10)) { throw "The server of the try did not start: $how" }
}
function Get-Asked { @(Get-Content $script:asked -ErrorAction SilentlyContinue | Where-Object { $_ -match ' GET /(\S+)$' } | ForEach-Object { $Matches[1] }) }
function Get-Update { Invoke-App 'update_state' }
# The player's own click on "Vérifier maintenant", up to the offer.
function Find-Update {
  Open-Screen 'settings'
  Click '#check-update'
  # The answer of this server, and not what was shown before.
  if (-not (Wait-For { $now = Get-Update; (Get-Asked) -contains 'latest.json' -and -not $now.checking -and $now.phase.kind -eq 'available' } 10)) { throw "No offer: $(Get-Update | ConvertTo-Json -Compress -Depth 5)" }
  Wait-Drawn
}
# "Mettre à jour", up to the reason why not.
function Request-Refusal([string]$shot) {
  # Else the reason of the time before could be read again.
  Invoke-App 'dismiss_update' | Out-Null
  if (-not (Wait-For { -not (Get-Update).failure } 5)) { throw 'The reason of the time before stays.' }
  Click '#update-now'
  $said = Wait-For { $now = Get-Update; if ($now.failure -and $now.phase.kind -in 'available', 'ready') { $now.failure } } 30
  Wait-Drawn
  [void](Invoke-Page "void document.querySelector('#update-title')?.scrollIntoView({ block: 'center' })")
  Wait-Drawn
  [Guard]::Rest(200)
  Save-Window $shot
  "$said"
}
# This Playprint and its tracking go on, and nothing was installed.
function Test-Goes-On($process) {
  $now = Get-Overview
  -not $process.HasExited -and $now.active -and -not $now.paused -and $now.status.kind -eq 'waiting' -and
  (Get-ItemProperty $entry).DisplayVersion -eq '9.0.0' -and -not (Get-Setups) -and
  @(Get-TestApps).Count -eq 1
}
# The setup that the app started from its own temporary folder, and no other.
function Get-Setups { [Own]::Named($inappSetup, @("$work\temporaire\")) }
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

function Test-Inapp { try { Test-InappSteps } finally { Stop-Server } }
function Test-InappSteps {
  # Again, right before the first of them runs.
  $why = Get-SourceRefusal $tryFolder "$(& git -C "$PSScriptRoot\..\.." rev-parse HEAD)"
  if ($why) { throw "Nothing is installed: $why" }
  Use-InventedData
  $code = Invoke-Quietly $tryOld @('/S', '/NS', "/D=$install")
  [Own]::Installing = $false
  if ($code -or -not (Test-Spot $testPlaces)) { throw "9.0.0 is not where it should be: exit code $code" }
  Check '9.0.0 est installée, dans le dossier de la version de test' ((Get-ItemProperty $entry).DisplayVersion -eq '9.0.0' -and (Get-EntryCount) -eq 1)

  # A player with settings of their own. No cover, and nothing asked by itself.
  $process = Open-App $installed
  Invoke-App 'set_cover_download' @{ allowed = $false } | Out-Null
  Invoke-App 'set_update_check' @{ automatic = $false } | Out-Null
  Invoke-App 'set_nickname' @{ name = 'Essai' } | Out-Null
  Invoke-App 'add_game' @{ name = 'Jeu de test'; path = $game } | Out-Null
  Set-AppTheme 'dark'
  Check "L'ouverture avec Windows est éteinte, et le reste" ((Invoke-App 'startup') -eq 'off' -and (Get-StartupLines) -ceq 'False False')

  Start-Server 'ok'
  Find-Update
  $offer = (Get-Update).offer
  Check 'La 9.1.0 est proposée, avec ses nouveautés' ($offer.version -eq '9.1.0' -and $offer.notes.Count -eq 2)
  Open-Screen 'overview'
  Check "La bande de l'Aperçu le dit aussi" ([bool](Wait-For { (Get-Text '.update-strip h2') -match '9\.1\.0' }))
  Save-Window '1-proposee'

  Open-Screen 'settings'
  [void](Start-Game)
  $said = Request-Refusal '2-jeu-ouvert'
  Check 'Un jeu est ouvert : refusée, avec son nom' ($said -match '^Jeu de test ') $said
  Check 'Rien n''est téléchargé pour autant' ((Get-Asked) -notcontains 'setup.exe')
  Close-Game
  [void][Win]::Focus($window)
  [void](Wait-For { (Get-Overview).status.kind -eq 'waiting' })

  Start-Server 'forged'
  $said = Request-Refusal '3-fichier-falsifie'
  Check 'Un fichier falsifié est refusé' ($said -match "n'est pas une version authentique" -and (Get-Asked) -contains 'setup.exe') $said
  Check 'Playprint continue, en 9.0.0' (Test-Goes-On $process)

  Start-Server 'early'
  Find-Update
  $said = Request-Refusal '4-installation-morte'
  Check 'Une installation qui meurt tout de suite est annoncée' ($said -match "s'est arrêtée avant de commencer") $said
  Check 'Playprint ne s''est pas fermé, et le suivi continue' (Test-Goes-On $process)

  Start-Server 'ok'
  Find-Update
  $before = Get-Everything
  $old = $process.Id
  $look = {
    $shown = [IntPtr]::Zero
    foreach ($one in Get-Setups) { $shown = [Win]::Find($one, '#32770', $true) }
    if ($shown -ne [IntPtr]::Zero) { [Win]::Shot($shown, "$Out\$($folders[$current])\5-installation.png") }
    @{ Apps = @(Get-TestApps | ForEach-Object Id); Setup = $shown -ne [IntPtr]::Zero }
  }
  Click '#update-now'
  $seen = Watch-Replacement $old $look
  Check 'Playprint se ferme, puis se rouvre tout seul' ($seen.Closed -and $seen.Next) ('{0:n1} s' -f $seen.Seconds)
  Check "La fenêtre d'installation se montre" $seen.Setup
  Check 'Jamais deux Playprint à la fois' ($seen.Most -eq 1) "$($seen.Most) au plus"
  if (-not $seen.Next) { throw 'Playprint did not come back.' }

  $process = Get-Process -Id $seen.Next
  $null = $process.Handle
  # Held by its handle now: its number cannot become another program's.
  if ("$([Own]::Named('playprint-test', @($installed)))" -ne "$($process.Id)") { throw 'The new Playprint is gone, or is not alone.' }
  Check 'C''est bien celui de ce passage, au même endroit' $true
  $script:window = Wait-For { [Win]::Find($process.Id, $windowClass, $true) } 15
  Check 'Sa fenêtre est visible' ([bool]$script:window)
  if (-not $script:window) { throw 'No Playprint window' }
  [void][Win]::Focus($script:window)
  if (-not (Wait-For { Invoke-Page "document.querySelector('h1') !== null" } 15)) { throw 'The page stayed empty' }
  $after = Get-Everything
  $outcome = (Get-Update).outcome
  Check 'C''est la 9.1.0, et elle le dit' ((Invoke-App 'settings').version -eq '9.1.0' -and (Get-ItemProperty $entry).DisplayVersion -eq '9.1.0' -and $outcome.kind -eq 'updated' -and $outcome.version -eq '9.1.0')
  foreach ($what in $before.Keys) { Check "Pareil qu'avant : $what" ($before[$what] -ceq $after[$what]) }
  Check 'Une seule installation, sans reste de l''ancienne' ((Get-EntryCount) -eq 1 -and -not (Test-Path "$installed.old") -and -not (Test-Path "$installed.old.part"))
  Wait-Drawn
  [Guard]::Rest(300)
  Save-Window '6-apres'
  Close-App $process
}
