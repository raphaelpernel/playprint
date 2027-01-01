# The update from the app itself, 9.0.0 to 9.1.0, tried by the player in front of the
# screen: `npm run update:try`. Three things: it is offered, it is refused during a
# game, then the real one. This script prepares, says what to do and what must be seen,
# and never clicks: the player does. Test identity, invented data and stores, no
# cover, and a server that only this PC reaches.
#
# The player says what they see. The script only states what it reads for certain: a
# moment it did not see is never held against the update. Three ends, see `Get-Verdict`.
# What stops it all along is in `desk.cs`.

$serverPort = 1431
$inappSetup = 'Playprint-9.1.0-setup'
# As in `release/try-server.mjs`.
$tryNotes = 'Une version inventée pour cet essai', 'Rien d''autre ne change'
# Milliseconds between two looks, then seconds without any Playprint nor setup.
$tryPause = 300
$tryPatience = 60

# Everything against this try. It only looks.
function Get-TryObstacles([switch]$Alone) {
  if ([Console]::IsInputRedirected) { "Cet essai te pose des questions : lance-le toi-même, dans un terminal." }
  if (Test-Administrator) { "Ce terminal est ouvert en tant qu'administrateur. Relance depuis un terminal normal." }
  $busy = [Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object Port -eq $serverPort
  if ($busy -and -not $Alone) { "Le port $serverPort est déjà pris : arrête le serveur d'essai." }
  # Asked without its lock: git would otherwise write its index again.
  $root = "$PSScriptRoot\..\.."
  $now = "$(& git --no-optional-locks -C $root rev-parse HEAD)$(if (& git --no-optional-locks -C $root status --porcelain) { ' modified' })"
  Get-SourceRefusal $tryFolder $now
}
function Stop-Server { if ($script:server -and -not $script:server.HasExited) { $script:server | Stop-Process -Force; [void]$script:server.WaitForExit(5000) } }
# What it was asked is in its own file, one line each.
function Start-Server {
  $script:asked = "$Out\$($folders[$current])\serveur.txt"
  $script:server = Start-Own node @('release/try.mjs serve') @{ WorkingDirectory = "$PSScriptRoot\..\.."; NoNewWindow = $true; RedirectStandardOutput = $script:asked; RedirectStandardError = "$($script:asked).erreurs" }
  if (-not (Wait-For { "$(Get-Content $script:asked -ErrorAction SilentlyContinue)" -match 'latest\.json: ' } 10)) { throw "Le serveur de l'essai n'a pas démarré." }
}
# Without it, what the app says of a download says nothing of the update.
function Test-Server { if ($server.HasExited) { throw 'Le serveur de l''essai s''est arrêté.' } }
function Get-Asked { @(Get-Content $script:asked -ErrorAction SilentlyContinue | Where-Object { $_ -match ' GET /(\S+)$' } | ForEach-Object { $Matches[1] }) }
function Get-Update { Invoke-App 'update_state' }
# The setup that the app started from its own temporary folder, and no other.
function Get-Setups { [Own]::Named($inappSetup) }
# What the server was asked for: without the setup, no update was tried.
function Test-Sent { (Get-Asked) -contains 'setup.exe' }
# The keys pressed in this terminal since the last time.
function Read-Keys { while ($key = $desk.Take()) { "$($key.Key)" } }

# What the whole try says of the update, and nothing else does. "Raté" needs the proof
# that the update was tried and did wrong: without it, a plain `throw`. "Réussi" needs
# that N was never pressed.
function Get-Verdict([string]$failed, [bool]$done, [string]$why, [string]$of = 'de la mise à jour') {
  if ($failed) { "Raté : $failed" } elseif ($done) { 'Réussi' } else { "Pas concluant, rien n'est dit $of : $why" }
}
# The first thing that is not as expected ends the try: what follows would not make sense.
function Assert-Seen([string]$what, [bool]$ok, [string]$from, [string]$detail) {
  # A stop closes the app: what is seen from then on is not judged.
  [Guard]::Check()
  Write-Line "$(if ($ok) { 'OK  ' } else { 'RATÉ' })  $what [$from]$(if ($detail) { " : $detail" })"
  if (-not $ok) { $script:tryFailed = "$what [$from]$(if ($detail) { " : $detail" })"; throw "RATÉ : $what" }
}
function Assert-Fact([string]$what, [bool]$ok, [string]$detail) { Assert-Seen $what $ok 'lu par le script' $detail }

# N, at a moment when nothing was asked.
function Assert-NoLate { if ('N' -in (Read-Keys)) { throw 'tu as appuyé sur N en dehors d''une question.' } }
# N counts from here to the answer, whatever the script reads meanwhile.
function Write-Step([string]$do, [string]$see) {
  [Guard]::Check()
  Assert-NoLate
  $script:no = $false
  Write-Line "`r`n$((++$script:step)). $do"
  Write-Line "   Tu dois voir : $see"
}
# Until it is so. N, and the player says that it is not: `$tried` is the proof that the
# update was tried at this step. What is read at the same time is judged first.
function Wait-Try([scriptblock]$done, [scriptblock]$tried, [switch]$Closes) {
  Write-Host "   (J'attends. Appuie sur N ici si ça ne se passe pas comme ça.)"
  while ($true) {
    if ('N' -in (Read-Keys)) { $script:no = $true }
    Test-Server
    $value = & $done
    if ($value) { Test-Server; return $value }
    if (-not $Closes -and $process.HasExited) { throw "Playprint Test s'est fermé avant la mise à jour." }
    if ($no) {
      if (-not (& $tried)) { throw "tu as répondu N à l'étape $step, mais rien ne montre que la mise à jour a été essayée." }
      Test-Server
      Assert-Seen "L'étape $step se passe comme écrit" $false 'dit par toi'
    }
    [Guard]::Rest($tryPause)
  }
}
# Only asked once the script has read that the update was tried.
function Confirm-Seen([string]$what) {
  # An Enter of before the question is not an answer, an N is one.
  [Guard]::Rest($tryPause)
  if ('N' -in (Read-Keys)) { $script:no = $true }
  if (-not $no) { Write-Host "   C'est bien ce que tu vois ? Entrée pour oui, N pour non." }
  while ($true) {
    $keys = @(Read-Keys)
    if ('N' -in $keys) { $script:no = $true }
    if ($no) { Test-Server; Assert-Seen $what $false 'dit par toi' }
    if ('Enter' -in $keys) { Assert-Seen $what $true 'dit par toi'; return }
    [Guard]::Rest([Math]::Min($tryPause, 50))
  }
}

# Every finished session of every game, by its number.
function Get-Sessions($overview) {
  $found = [ordered]@{}
  foreach ($game in $overview.games) {
    $offset = 0
    do {
      $page = Invoke-App 'history' @{ game = $game.id; span = @{ kind = 'all' }; offset = $offset; limit = 50 }
      foreach ($row in $page.rows) { $found["session $($row.id)"] = "$($game.id) $($row | ConvertTo-Json -Compress -Depth 4)" }
      $offset += @($page.rows).Count
    } while ($offset -lt $page.total -and @($page.rows).Count)
    if ($offset -ne $page.total) { throw "L'historique n'a pas pu être lu en entier." }
  }
  $found
}
# What an update must not change, one line for each thing. Quick: without the sessions.
function Get-Everything([switch]$Quick) {
  $overview = Read-Settled
  $settings = Invoke-App 'settings'
  $all = if ($Quick) { [ordered]@{} } else { Get-Sessions $overview }
  foreach ($game in $overview.games) { $all["jeu $($game.id)"] = "$($game.name)|$($game.path)|$($game.totalMs)|$($game.sessions)|$($game.ignored)" }
  $all['total'] = "$($overview.totalMs)"
  $all['pseudo'] = "$($overview.nickname)"
  $all['réglages'] = "$($settings.theme) $($settings.coverDownload) $((Get-Update).automatic)"
  $all['suivi'] = "$($overview.active) $($overview.paused) $($overview.firstLaunch)"
  $all
}
function Compare-Everything($before, $after) {
  @($before.Keys) + @($after.Keys) | Select-Object -Unique | Where-Object { -not $before.Contains($_) -or -not $after.Contains($_) -or $before[$_] -cne $after[$_] }
}
# In the app it only lives in memory: on, the player turned it on.
function Assert-StartupOff {
  if ((Invoke-App 'startup') -ne 'off') { throw 'l''ouverture avec Windows a été allumée dans Playprint Test : il faut la laisser éteinte.' }
}

# 9.0.0 in the folder of this try, opened with settings of its own.
function Open-Try {
  # Again, right before the first setup runs.
  $why = Get-SourceRefusal $tryFolder "$(& git -C "$PSScriptRoot\..\.." rev-parse HEAD)"
  if ($why) { throw $why }
  Use-InventedData
  # From here on a silent setup is left to finish after a stop: the app starts one too.
  $code = Invoke-Quietly $tryOld @('/S', '/NS', "/D=$install")
  if ($code -or -not (Test-Path $installed) -or (Get-ItemProperty $entry).UninstallString -cne "`"$install\uninstall.exe`"") { throw "La 9.0.0 n'est pas là où elle doit être : code $code" }
  $script:process = Open-App $installed
  Invoke-App 'set_cover_download' @{ allowed = $false } | Out-Null
  Invoke-App 'set_update_check' @{ automatic = $false } | Out-Null
  Invoke-App 'set_nickname' @{ name = 'Essai' } | Out-Null
  Invoke-App 'set_theme' @{ theme = 'dark' } | Out-Null
  Invoke-App 'add_game' @{ name = 'Jeu de test'; path = $game } | Out-Null
}
function Test-Try {
  $script:step = 0
  $script:tryFailed = ''
  $script:tryDone = $false
  try { Test-TrySteps; $script:tryDone = $true } finally { Stop-Server }
}
function Test-TrySteps {
  Write-Line 'Je prépare Playprint Test 9.0.0, avec des données inventées. Une minute au plus.'
  Open-Try
  Start-Server
  Write-Line 'Tout se passe dans la fenêtre de Playprint Test. Laisse ce terminal visible à côté.'

  Write-Step 'Va dans « Réglages », puis « Mises à jour », et clique sur « Vérifier maintenant ».' '« Playprint 9.1.0 est disponible », avec deux nouveautés.'
  $asks = { @(Get-Asked | Where-Object { $_ -eq 'latest.json' }).Count }
  # The server first: once it was asked, the app is either checking or has its answer.
  $offer = Wait-Try { if (& $asks) { $now = Get-Update; if (-not $now.checking -and ($now.failure -or $now.phase.kind -ne 'idle')) { $now } } } $asks
  if (Test-Sent) { throw 'tu as cliqué sur « Mettre à jour » avant que je le demande.' }
  Assert-Fact 'La vérification aboutit' (-not $offer.failure) $offer.failure
  Assert-Fact 'La 9.1.0 est proposée, avec ses deux nouveautés' ($offer.phase.kind -eq 'available' -and $offer.offer.version -eq '9.1.0' -and (@($offer.offer.notes) -join '|') -ceq ($tryNotes -join '|'))
  Confirm-Seen 'Tu as vu la proposition'

  [void](Start-Game)
  if (Test-Sent) { throw 'tu as cliqué sur « Mettre à jour » avant que je le demande.' }
  $checks = & $asks
  Write-Step 'Une petite fenêtre vide vient de s''ouvrir : elle joue le rôle d''un jeu. Laisse-la ouverte, reviens dans Playprint Test et clique sur « Mettre à jour ».' 'un refus : « Jeu de test était ouvert ».'
  # Either one ends the wait: until then, nothing shows that the update was tried.
  $refusal = Wait-Try {
    $now = Get-Update
    $sent = Test-Sent
    # Looked at last: closed by then, it was perhaps no longer there at the click.
    if ($gameProcess.HasExited) { throw 'la petite fenêtre qui joue le rôle du jeu a été fermée.' }
    if ($sent) { Test-Server; Assert-Fact 'Rien n''est téléchargé pendant un jeu' $false }
    if ($now.failure) { $now }
  } { $false }
  if ((& $asks) -ne $checks) { throw 'tu as cliqué sur « Vérifier maintenant » au lieu de « Mettre à jour ».' }
  if ($refusal.failure -match '^Windows ') { throw $refusal.failure }
  Assert-Fact 'La mise à jour est refusée à cause du jeu' ($refusal.failure -match '^Jeu de test ') $refusal.failure
  Confirm-Seen 'Tu as vu ce refus'
  # The game first: still there, whatever was asked before was asked during it.
  $sent = Test-Sent
  if ($gameProcess.HasExited) { throw 'la petite fenêtre qui joue le rôle du jeu a été fermée.' }
  Assert-Fact 'Rien n''a été téléchargé pendant le jeu' (-not $sent)
  Close-Game
  # Its session is over, or the comparison below would see it end.
  if (-not (Wait-For { $now = Get-Overview; $now.status.kind -eq 'waiting' -and -not ($now.recent | Where-Object open) } 60)) { throw 'La session du jeu de test ne s''est pas terminée.' }
  # The game is closed: a click that came too early is allowed to download.
  if ((Test-Sent) -or (Get-Update).phase.kind -ne 'available') { throw 'un téléchargement a commencé avant que je le demande.' }

  Assert-StartupOff
  $script:before = Get-Everything
  $old = $process
  Write-Step 'J''ai fermé cette fenêtre. Clique encore sur « Mettre à jour », puis ne touche plus à rien.' 'Playprint Test se ferme, une petite fenêtre avance toute seule, puis il se rouvre : « Playprint est à jour : version 9.1.0 ».'
  $script:process = Wait-Restart $old $refusal.failure
  $null = $process.Handle
  # Its page, then the end of the setup: both may still be on their way.
  if (-not (Wait-For { try { Invoke-Page "document.querySelector('h1') !== null" } catch { [Guard]::Check() } } 30)) { throw 'La page de Playprint Test ne répond pas.' }
  [void](Wait-For { -not (Get-Setups) -and -not (Test-Path "$installed.old") -and -not (Test-Path "$installed.old.part") } 30)
  if (Get-Setups) { throw 'l''installation n''a pas fini.' }

  Assert-Alone $old
  $version = (Invoke-App 'settings').version
  $listed = (Get-ItemProperty $entry).DisplayVersion
  Assert-Fact 'C''est la 9.1.0, pour elle et pour Windows' ($version -eq '9.1.0' -and $listed -eq '9.1.0') "$version, $listed"
  Assert-Fact 'Une seule installation, sans reste de l''ancienne' ((Get-EntryCount) -eq 1 -and -not (Test-Path "$installed.old") -and -not (Test-Path "$installed.old.part"))
  # Already so in the old program: the player did it, not the update.
  $early = @($last.Keys | Where-Object { $last[$_] -cne $before[$_] })
  if ($early) { throw "quelque chose a changé dans Playprint Test juste avant la mise à jour : $($early -join ', ')." }
  $after = Get-Everything
  $changed = @(Compare-Everything $before $after)
  Assert-Fact "Rien n'a changé : $(@($before.Keys -like 'session *').Count) sessions et $(@($before.Keys -like 'jeu *').Count) jeux, un par un, et les réglages" (-not $changed) ($changed -join ', ')
  Assert-Fact 'Rien n''est écrit dans la liste de démarrage de Windows' (-not ($testPlaces.Lists | Where-Object { Test-Entry $_ $name }))
  Assert-StartupOff
  Confirm-Seen 'Tu as vu Playprint Test se rouvrir et dire qu''il est à jour'
  Assert-Alone $old
  Assert-NoLate
  Write-Line "`r`nC'est fini, merci. Je ferme Playprint Test et je range."
}
# The other Playprint Test, once the old one is gone. What is between is not judged.
function Wait-Restart($old, [string]$already) {
  $script:nobody = $null
  $script:last = @{}
  Wait-Try -Closes {
    $next = @(Get-TestApps | Where-Object Id -ne $old.Id)
    $gone = $old.HasExited
    $sent = Test-Sent
    if ($gone) {
      if (-not $sent) { throw 'Playprint Test s''est fermé avant de demander l''installation.' }
      if ($next) { return $next[0] }
      if (Get-Setups) { $script:nobody = $null }
      elseif (-not $script:nobody) { $script:nobody = [Diagnostics.Stopwatch]::StartNew() }
      elseif ($script:nobody.Elapsed.TotalSeconds -gt $tryPatience) { Test-Server; Assert-Fact 'Playprint Test se rouvre' $false "ni lui ni l'installation ne tournent depuis $tryPatience s" }
      return
    }
    # Its page may go at any moment: no answer says nothing.
    $now = try { Get-Update } catch { [Guard]::Check() }
    if ($now.cancelled) { throw 'le téléchargement a été annulé.' }
    if ($now.failure -and $now.failure -cne $already) {
      # Windows, a real game or a full disk: not the update.
      if (-not (Test-Sent) -or $now.failure -match '^Windows |était ouvert|assez de place') { throw $now.failure }
      Test-Server; Assert-Fact 'La mise à jour s''installe' $false $now.failure
    }
    # What the player changes before the click is not the update: read until then. Read
    # again until the old program closes, to know what it already showed.
    $seen = try { Get-Everything -Quick:$sent } catch { [Guard]::Check() }
    if ($seen -and -not $old.HasExited) { if (Test-Sent) { $script:last = $seen } else { $script:before = $seen } }
  } { Test-Sent }
}
function Assert-Alone($old) {
  # A moment for one that only says that the other is there.
  [void](Wait-For { @(Get-TestApps).Count -eq 1 } 5)
  $apps = @(Get-TestApps)
  # Gone, or opened again: somebody did it, or nothing says who.
  if ($process.Id -notin @($apps | ForEach-Object Id)) { throw 'le nouveau Playprint Test a été fermé.' }
  Assert-Fact 'L''ancien programme est parti, un seul Playprint Test tourne' ($old.HasExited -and $apps.Count -eq 1 -and $apps[0].Path -eq $installed) "$($apps.Count) ouvert"
}
