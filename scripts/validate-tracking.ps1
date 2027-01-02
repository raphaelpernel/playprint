# Real Windows validation of lot 2A. Four short scenarios, one at a time:
# each takes the foreground for about a minute, then gives it back.
#
#   npm run app:build:test
#   cargo build --release -p playprint-test-window
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/validate-tracking.ps1 -Scenario pause
#   ... -Scenario system
#   ... -Scenario crash
#   ... -Scenario games
#
# Uses the "Playprint Test" build and its own data folder, never the installed
# app. The PC is never locked nor put to sleep: the messages Windows would send
# are sent to the test build's own hidden window, and count as simulated.
param(
  [Parameter(Mandatory)][ValidateSet('pause', 'system', 'crash', 'games')][string]$Scenario,
  [string]$Out,
  [int]$Port = 9333
)
# Windows PowerShell leaves $PSScriptRoot empty in the defaults above.
if (-not $Out) { $Out = "$PSScriptRoot\..\.validation" }
. "$PSScriptRoot\harness.ps1"
. "$PSScriptRoot\tray.ps1"

function Add-TestGame([string]$name, [string]$file) {
  [void](Invoke-Page "window.__TAURI_INTERNALS__.invoke('add_game', { name: '$name', path: '$($file -replace '\\', '\\')' })")
}
function Start-Game([string]$file, [string[]]$options) {
  $started = if ($options) { Start-Process $file $options -PassThru } else { Start-Process $file -PassThru }
  $shown = Wait-For { [Win]::Find($started.Id, 'PlayprintTestWindow', $true) }
  if (-not $shown) { throw "No window for $file" }
  $script:gameWindows += $shown
  $shown
}
function Click([string]$selector) { [void](Invoke-Page "document.querySelector('$selector').click()") }
function Get-Text([string]$selector) { Invoke-Page "document.querySelector('$selector')?.textContent ?? ''" }
function Get-PauseName { Invoke-Page "document.querySelector('#pause')?.title ?? ''" }
# What Windows would send, to this process's hidden window only.
function Send-SystemEvent([int]$message, [int]$detail) {
  $listener = [Win]::Find($process.Id, 'PlayprintSystemEvents', $false)
  if ($listener -eq [IntPtr]::Zero) { throw 'No hidden window' }
  [void][Win]::SendMessage($listener, $message, [IntPtr]$detail, [IntPtr]::Zero)
}
# Sessions are compared, not totals: a closed session under 30 s leaves them.
function Get-Played($overview) { ($overview.recent | Measure-Object durationMs -Sum).Sum }
function Test-Same($before, $after) { (Get-Played $after) -eq (Get-Played $before) -and $after.recent.Count -eq $before.recent.Count }
function Get-DataText {
  (Get-ChildItem $data -Filter 'playprint*' -File | ForEach-Object {
      $stream = [IO.File]::Open($_.FullName, 'Open', 'Read', 'ReadWrite')
      $reader = New-Object IO.StreamReader($stream, [Text.Encoding]::UTF8)
      $reader.ReadToEnd(); $reader.Close()
    }) -join ''
}

function Test-Pause {
  $script:process = Start-App
  Add-TestGame 'Jeu de test' $game
  $front = Start-Game $game
  Hold $front 7
  Check 'The game counts' ((Get-Overview).status.kind -eq 'inGame')
  Click '#pause'
  $paused = Get-Overview
  Check 'Pause from the screen ends the session at once' ($paused.status.kind -eq 'paused' -and -not $paused.recent[0].open)
  Hold $front 5
  Check 'Nothing counts while paused' (Test-Same $paused (Get-Overview))
  Invoke-TrayMenu $process.Id 'Reprendre' "$Out\menu-en-pause.png"
  Check 'The menu shows the pause' ($menuTexts[0] -match '^En pause' -and $menuTexts -contains 'Reprendre') ($menuTexts -join ', ')
  $resumed = Get-Overview
  Check 'Reprendre from the menu' (-not $resumed.paused -and (Get-PauseName) -eq 'Mettre en pause')
  Hold $front 6
  $again = Get-Overview
  Check 'After resuming, another session' ($again.recent.Count -eq 2 -and $again.recent[0].open -and -not $again.recent[1].open)
  Invoke-TrayMenu $process.Id 'Mettre en pause' "$Out\menu-en-jeu.png"
  Check 'The menu names the current game' ($menuTexts[0] -match 'Jeu de test') ($menuTexts -join ', ')
  [void](Wait-For { (Get-Text '.tracking .badge') -eq 'En pause' })
  Check 'Pause from the menu shows on the screen' ((Get-Text '.tracking .badge') -eq 'En pause' -and (Get-PauseName) -eq 'Reprendre')

  $before = Get-Overview
  Invoke-TrayMenu $process.Id 'Quitter'
  Check 'Quitter ends the process' ($process.WaitForExit(5000))
  $script:process = Start-App
  Hold $front 5
  $kept = Get-Overview
  Check 'Still paused after quitting and reopening' ($kept.paused -and $kept.status.kind -eq 'paused' -and (Test-Same $before $kept))
  & node "$PSScriptRoot\page.mjs" $Port shot "$Out\ecran-en-pause.png"
  Click '#pause'
}

# The messages are simulated; the window, the build and the answers of Windows
# about the session are real. The session is really open here, so a lock message
# alone is exactly a lock whose unlock was missed.
function Test-System {
  $script:process = Start-App
  Add-TestGame 'Jeu de test' $game
  $front = Start-Game $game
  $lock, $power = 0x2B1, 0x218

  Hold $front 5
  Send-SystemEvent $lock 7
  $ended = Get-Overview
  Check 'A lock message ends the session and says so' ($ended.status.kind -eq 'locked' -and -not $ended.recent[0].open)
  Hold $front 9
  $after = Get-Overview
  Check 'Missed unlock: counts again by itself, in another session' ($after.status.kind -eq 'inGame' -and $after.recent.Count -eq 2)

  Send-SystemEvent $power 4
  $ended = Get-Overview
  Hold $front 5
  $still = Get-Overview
  Check 'A suspend message ends the session and adds nothing' (-not $ended.recent[0].open -and $still.status.kind -eq 'asleep' -and (Test-Same $ended $still))
  [void](Wait-For { (Get-Text '.tracking .badge') -match 'arr' })
  & node "$PSScriptRoot\page.mjs" $Port shot "$Out\suivi-arrete.png"
  Send-SystemEvent $power 18
  Hold $front 5
  Check 'After the resume message, another session' ((Get-Overview).recent.Count -eq 3)

  Send-SystemEvent $power 4
  $ended = Get-Overview
  Hold $front 24
  $still = Get-Overview
  Check 'Missed resume: nothing counts before 30 s' ($still.status.kind -eq 'asleep' -and (Test-Same $ended $still))
  Hold $front 14
  $after = Get-Overview
  Check 'Missed resume: counts again by itself, in another session' ($after.status.kind -eq 'inGame' -and $after.recent.Count -eq 4)

  Click '#pause'
  Send-SystemEvent $lock 7
  Hold $front 8
  Check 'A missed unlock does not lift the pause' ((Get-Overview).status.kind -eq 'paused')
}

function Test-Crash {
  $script:process = Start-App
  Add-TestGame 'Jeu de test' $game
  $front = Start-Game $game
  [void][Win]::Focus($front)
  $watch = [Diagnostics.Stopwatch]::StartNew()
  Hold $front 43
  $shown = Get-Overview
  $process | Stop-Process -Force
  $played = $watch.Elapsed.TotalSeconds
  $process.WaitForExit()
  Check 'The session was running when the process was killed' ($shown.recent[0].open)
  Get-Process playprint-test-window | Stop-Process -Force
  Start-Sleep 2
  foreach ($restart in 1, 2) {
    $script:process = Start-App
    $found = Get-Overview
    $session = $found.recent[0]
    $kept = $session.durationMs / 1000
    Check "Restart ${restart}: one session, closed" ($found.recent.Count -eq 1 -and -not $session.open -and $session.counted)
    Check "Restart ${restart}: at most 15 s lost" ($kept -le $played -and $played - $kept -le 15) ('{0:n1} s played, {1:n1} s kept' -f $played, $kept)
    Check "Restart ${restart}: totals agree" ($found.totalMs -eq $session.durationMs -and $found.games[0].totalMs -eq $session.durationMs -and $found.games[0].sessions -eq 1)
    if ($restart -eq 1) {
      & node "$PSScriptRoot\page.mjs" $Port shot "$Out\apres-arret-force.png"
      $process | Stop-Process -Force
      $process.WaitForExit()
      Start-Sleep 2
    }
  }
}

function Test-Games {
  $moved = "$Out\deplace\playprint-test-window.exe"
  $second = "$Out\second\playprint-test-window.exe"
  $protected = "$Out\protege\programme-protege.exe"
  foreach ($copy in $moved, $second, $protected) {
    New-Item -ItemType Directory -Force (Split-Path $copy) | Out-Null
    Copy-Item $game $copy -Force
  }
  $script:process = Start-App
  Add-TestGame 'Jeu de test' $game
  Add-TestGame 'Second jeu' $second
  [void](Wait-For { Invoke-Page "document.querySelectorAll('[id^=game-]').length === 2" })
  $old = Start-Game $game
  Hold $old 7
  $before = Get-Overview

  $id = $before.games[0].id
  Use-GameMenu $id "#change-$id"
  [void](Wait-For { Invoke-Page "document.querySelector('#choose-file') !== null" })
  Click '#choose-file'
  Submit-FilePicker $second
  [void](Wait-For { (Get-Text '.dialog [role=alert]') -ne '' })
  Check 'A file of another game is refused' ((Get-Text '.dialog [role=alert]') -match 'Second jeu') (Get-Text '.dialog [role=alert]')
  & node "$PSScriptRoot\page.mjs" $Port shot "$Out\fichier-refuse.png"
  Click '#choose-file'
  Submit-FilePicker $moved
  $changed = Wait-For { Get-Overview | Where-Object { $_.games[0].path -eq $moved } }
  Check 'The file is changed, name and hours kept' ($changed.games[0].id -eq $before.games[0].id -and $changed.games[0].name -eq 'Jeu de test' -and (Get-Played $changed) -ge (Get-Played $before))
  Hold $old 5
  Check 'The old file no longer counts' (Test-Same $changed (Get-Overview))
  $new = Start-Game $moved
  Hold $new 6
  $counting = Get-Overview
  Check 'The new file counts' ($counting.status.kind -eq 'inGame' -and $counting.recent.Count -eq $changed.recent.Count + 1)

  Use-GameMenu $id "#ignore-$id"
  $ignored = Wait-For { Get-Overview | Where-Object { $_.games[0].ignored } }
  Check 'Ignorer ends the running session and keeps the hours' (-not $ignored.recent[0].open -and (Get-Played $ignored) -ge (Get-Played $counting))
  Hold $new 5
  Check 'An ignored game does not count' (Test-Same $ignored (Get-Overview))
  $said = Get-Text '.game-notices'
  $focused = Invoke-Page 'document.activeElement.getAttribute("aria-label")'
  Check 'Its page says it, and the keyboard focus stays on its menu' ($said -match 'est ignor' -and $focused -eq 'Actions pour Jeu de test') $focused
  & node "$PSScriptRoot\page.mjs" $Port shot "$Out\jeu-ignore.png"
  Use-GameMenu $id "#ignore-$id"
  Hold $new 6
  Check 'Ne plus ignorer counts again' ((Get-Overview).recent.Count -eq $ignored.recent.Count + 1)

  # Its own process refuses to be opened, as a protected game would.
  $refused = Start-Game $protected @('--refuse')
  Hold $refused 5
  $denied = Get-Overview
  Check 'A refused program shows as not identifiable' ($denied.status.kind -eq 'unidentified' -and $denied.deniedUtcMs)
  & node "$PSScriptRoot\page.mjs" $Port shot "$Out\jeu-non-identifiable.png"
  Hold $refused 4
  Check 'It counts nothing' ((Test-Same $denied (Get-Overview)))
  Hold $new 6
  $back = Get-Overview
  Check 'The other game still counts, in the same session' ($back.status.kind -eq 'inGame' -and $back.recent.Count -eq $denied.recent.Count -and (Get-Played $back) -gt (Get-Played $denied))
  $text = Get-DataText
  Check 'No trace of the refused program' ($text -match 'deplace' -and $text -notmatch 'protege')
}

$gameWindows = @()
$failures = 0
Initialize-Test 'deplace', 'second', 'protege'
try {
  switch ($Scenario) { 'pause' { Test-Pause } 'system' { Test-System } 'crash' { Test-Crash } 'games' { Test-Games } }
} finally {
  # The refused window cannot be stopped from outside, only closed.
  $gameWindows | ForEach-Object { [void][Win]::PostMessage($_, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
  Stop-Test
  Start-Sleep 2
  Remove-TestData
  'deplace', 'second', 'protege' | ForEach-Object { if (Test-Path "$Out\$_") { Remove-Item -Recurse -Force "$Out\$_" } }
}
"`n$failures failure(s)"
exit $failures
