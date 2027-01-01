# The try with the player, from its first line to its last, with an invented app, player
# and server: no window, no setup, no click, and nothing of an installed Playprint is
# read or written. Part of `npm test`, about half a minute.
Add-Type -ReferencedAssemblies System.Drawing -Path "$PSScriptRoot\..\guard.cs", "$PSScriptRoot\..\windows.cs", "$PSScriptRoot\desk.cs", "$PSScriptRoot\fake.cs"
. "$PSScriptRoot\..\harness.ps1"
. "$PSScriptRoot\..\setup.ps1"
. "$PSScriptRoot\update.ps1"
. "$PSScriptRoot\try.ps1"
$work = New-Item -ItemType Directory "$env:TEMP\playprint-try-$PID"
$registry = "HKCU:\Software\playprint-try-$PID"
# Startup lists and places of its own, none of Windows.
$testPlaces = Get-TestPlaces @{ Local = "$work\local"; Roaming = "$work\roaming"; Programs = "$work\menu"; Desktop = "$work\bureau"; Registry = $registry }
$entry = $testPlaces.Keys[0]
$run = $testPlaces.Lists[0]
$install = "$work\programme"
$installed = "$install\playprint-test.exe"
New-Item -ItemType Directory $install, "$work\essai" | Out-Null
New-Item -Force (@($entry) + $testPlaces.Lists) | Out-Null
[IO.File]::WriteAllText($installed, 'x')
$Out = "$work"; $current = 'try'; $folders = @{ 'try' = 'essai' }
$tryPause = 1; $tryPatience = 0.2

# Everything the course does goes by here, one turn each. At its turn, something
# happens, as long as the watch needs to see it.
function Step-Fake {
  if (++$fake.Turn -eq $fake.At) { & $fake.Happens; $limit = [Diagnostics.Stopwatch]::StartNew(); while (-not [Guard]::Reason -and $limit.ElapsedMilliseconds -lt 2000) { Start-Sleep -Milliseconds 5 } }
  if ($fake.Turn -gt 2000) { throw 'It waits for something that never comes.' }
}
# Nothing starts once it is stopped: the real guard answers.
function Start-Fake([string]$path) { [void][Guard]::Run({ $fake.Started++ }); [pscustomobject]@{ Id = ++$fake.Ids; HasExited = $false; Path = $path; Handle = 1 } }
function Get-SourceRefusal { Step-Fake }
function Use-InventedData { Step-Fake }
function Invoke-Quietly { Step-Fake; [void](Start-Fake 'setup'); 0 }
function Open-App { Step-Fake; $fake.App = Start-Fake $installed; $fake.Apps = @($fake.App); $fake.App }
function Start-Own([string]$file, $options, $more) { Step-Fake; $one = Start-Fake $file; [IO.File]::WriteAllText($more.RedirectStandardOutput, "latest.json: ok`r`n"); $one }
function Stop-Server { $fake.Served = $false }
function Ask-Fake([string]$what) { [IO.File]::AppendAllText($asked, "12:00:00 GET /$what`r`n") }
function Start-Game { Step-Fake; $script:gameProcess = Start-Fake 'jeu'; $fake.Session = $true; & $fake.Early }
function Close-Game { Step-Fake; $fake.Session = $false; $gameProcess.HasExited = $true; & $fake.Late }
function Get-Setups { Step-Fake; if ($fake.Setup) { 1 } }
function Get-EntryCount { Step-Fake; 1 }
function Get-Overview {
  Step-Fake
  $games = 1, 2, 3 | ForEach-Object { $id = $_; [pscustomobject]@{ id = $id; name = "Jeu $id"; path = ''; totalMs = ($fake.Sessions | Where-Object game -eq $id | Measure-Object ms -Sum).Sum; sessions = 1; ignored = $id -eq 3 } }
  [pscustomobject]@{ active = $true; paused = $false; detecting = $false; nickname = 'Essai'; firstLaunch = $null; status = @{ kind = 'waiting' }; games = $games; recent = @(@{ open = $false }); totalMs = ($fake.Sessions | Measure-Object ms -Sum).Sum }
}
function Invoke-Page { Step-Fake; $true }
# A key that is pressed while the script reads something, and not when it asks.
function Press-Fake([string]$reads) {
  if ($reads -ne $fake.Slip[0] -or $fake.Step -ne $fake.Slip[1] -or $fake.Answers -ne $fake.Slip[2]) { return }
  if ($fake.Slip[3] -eq 'N') { $desk.Press('n', 'N', $false) } else { $desk.Press("`r", 'Enter', $false) }
  $fake.Slip = @('', 0, 0, '')
  try { [void]$desk.LastInput() } catch { }
}
function Invoke-App([string]$command, $options) {
  Step-Fake
  Press-Fake $command
  if ($command -eq $fake.Breaks) { throw 'Page: no answer' }
  switch ($command) {
    'startup' { $fake.Startup }
    'settings' { [pscustomobject]@{ theme = $fake.Theme; coverDownload = $false; version = $fake.Version } }
    'update_state' { [pscustomobject]$fake.Update }
    'history' {
      $all = @($fake.Sessions | Where-Object game -eq $options.game)
      [pscustomobject]@{ total = $all.Count; rows = @($all | Select-Object -Skip $options.offset -First ([Math]::Min($options.limit, 50)) | ForEach-Object { [pscustomobject]@{ id = $_.id; durationMs = $_.ms } }) }
    }
  }
}
function Get-TestApps {
  Step-Fake
  Press-Fake 'apps'
  # Clicked: what is seen of it, one look after the other.
  if ($fake.Looks.Count) { $look, $fake.Looks = $fake.Looks; & $look }
  $fake.Apps
}
# The old one goes, then another comes. Nothing says that both moments are seen.
$goes = { $fake.App.HasExited = $true; $fake.Apps = @() }
$comes = { $fake.App.HasExited = $true; $fake.Apps = @(Start-Fake $installed); $fake.Version = '9.1.0'; $fake.Update.failure = $null; Set-ItemProperty $entry DisplayVersion '9.1.0'; & $fake.Change }
# What the player does, once told.
$clicks = @{
  1 = { Ask-Fake 'latest.json'; $fake.Update.phase = @{ kind = 'available' }; $fake.Update.offer = @{ version = '9.1.0'; notes = $tryNotes } }
  2 = { $fake.Update.failure = 'Jeu de test était ouvert, la mise à jour n''a pas été lancée.' }
  3 = { Ask-Fake 'setup.exe'; $fake.Looks = @({ }, $goes, { }, $comes) }
}
function Write-Line([string]$text) {
  Step-Fake
  $fake.Said += $text
  if ($text -match '^\s*(\d)\. ') { $fake.Step = [int]$Matches[1]; & $(if ($fake.Do[$fake.Step]) { $fake.Do[$fake.Step] } else { $clicks[$fake.Step] }) }
}
# `Says` is where the player answers N: a step, or `vu` and the step for what is seen.
function Write-Host([string]$text) {
  Step-Fake
  if ($text -match 'Entrée pour oui') { $fake.Answers++; if ($fake.Says -eq "vu $($fake.Step)") { $desk.Press('n', 'N', $false) } else { $desk.Press("`r", 'Enter', $false) } }
  elseif ($fake.Says -eq "$($fake.Step)") { $desk.Press('n', 'N', $false) }
  try { [void]$desk.LastInput() } catch { }
}
function Check([string]$what, [bool]$ok, [string]$detail = '') { if (-not $ok) { $script:failures++ }; '{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" }) | Out-Default }
# Gives the verdict, as `pass.ps1` would write it.
function Invoke-Try([hashtable]$change = @{}) {
  $sessions = 1..75 | ForEach-Object { @{ id = $_; game = $(if ($_ -le 60) { 1 } elseif ($_ -le 70) { 2 } else { 3 }); ms = 60000 + $_ } } | ForEach-Object { [pscustomobject]$_ }
  $script:fake = @{ Turn = 0; At = 0; Happens = { }; Started = 0; Ids = 0; Served = $true; App = $null; Apps = @(); Looks = @(); Setup = $false; Session = $false; Step = 0; Said = @(); Says = ''; Answers = 0; Slip = @('', 0, 0, ''); Do = @{}; Change = { }; Breaks = ''
    Startup = 'off'; Theme = 'dark'; Early = { }; Late = { }; Version = '9.0.0'; Sessions = $sessions; Update = @{ failure = $null; cancelled = $false; checking = $false; automatic = $false; phase = @{ kind = 'idle' }; offer = $null } }
  foreach ($one in $change.Keys) { $fake[$one] = $change[$one] }
  Set-ItemProperty $entry DisplayVersion '9.0.0'; Set-ItemProperty $entry UninstallString "`"$install\uninstall.exe`""
  # Forgets the stop of the time before.
  [Guard].GetField('reason', 'NonPublic, Static').SetValue($null, $null)
  $script:desk = New-Object FakeTry
  $desk.Open()
  [Guard]::Start($desk, 60)
  $why = ''
  try { Test-Try } catch { $why = "$_" } finally { [Guard]::Stop(); $desk.Close() }
  if ([Guard]::Reason) { $why = [Guard]::Reason }
  Get-Verdict $tryFailed $tryDone $why
}
# Those whose end is another one than written here.
function Test-Ends([string]$expected, $cases) {
  foreach ($name in $cases.Keys) { $said = Invoke-Try $cases[$name]; if ($said -notmatch $expected -or $fake.Served -or ($cases[$name].Steps -and $fake.Step -ne $cases[$name].Steps)) { "${name}: $said, step $($fake.Step)" } }
}
$failures = 0
try {
  $said = Invoke-Try
  $turns = $fake.Turn
  $facts = @($fake.Said -match '^OK')
  Check 'The try goes from the offer to the new version' ($said -ceq 'Réussi' -and -not $fake.Served -and -not $fake.Session) $said
  $order = $fake.Said -match '^\s*\d\. ' | ForEach-Object { $_.Trim().Substring(0, 2) }
  Check 'Three things, each with what must be seen' (($order -join ' ') -eq '1. 2. 3.' -and @($fake.Said -match 'Tu dois voir : \S').Count -eq 3) ($order -join ' ')
  Check 'Each line says who saw it' (@($facts -match '\[lu par le script\]').Count -ge 8 -and @($facts -match '\[dit par toi\]').Count -eq 3 -and @($facts -notmatch '\[(lu par le script|dit par toi)\]').Count -eq 0) "$($facts.Count) lines"
  Check 'Every session is compared' ([bool]($facts -match '75 sessions et 3 jeux'))

  # A stop at every point of the course, whatever it is doing. The last two are the
  # lines written once everything was seen: only there, the end is already known.
  $clock = [Diagnostics.Stopwatch]::StartNew()
  $bad = foreach ($turn in 1..$turns) {
    $said = Invoke-Try @{ At = $turn; Happens = { $desk.Press([char]3, 'C', $true); $fake.Was = $fake.Started } }
    if ($said -notmatch $(if ($turn -gt $turns - 2) { '^(Réussi$|Pas concluant.*demandé)' } else { '^Pas concluant.*demandé' }) -or $fake.Served -or $fake.Started -ne $fake.Was -or $desk.Left -ne 1 -or $fake.Turn - $turn -gt 12) { "$turn of ${turns}: $said, $($fake.Turn - $turn) turns later" }
  }
  Check "Ctrl+C stops it at each of its $turns points, and nothing starts afterwards" ($turns -gt 60 -and -not $bad) "$(@($bad)[0..3] -join ' / ') $([int]$clock.Elapsed.TotalSeconds) s"
  $bad = foreach ($case in @({ $desk.Said = 'game' }, 'jeu est ouvert'), @({ $desk.Said = 'unknown' }, 'ne dit pas'), @({ $desk.Said = 'quoi' }, 'ne dit pas'), @({ $desk.Own = $true }, 'ton Playprint'), @({ $desk.Wide = $true }, 'plein écran')) {
    foreach ($turn in 1, [int]($turns / 4), [int]($turns / 2), ($turns - 2)) {
      $said = Invoke-Try @{ At = $turn; Happens = $case[0] }
      if ($said -notmatch "^Pas concluant.*$($case[1])") { "$($case[1]), ${turn}: $said" }
    }
  }
  Check 'So do a game, a full screen and the installed Playprint' (-not $bad) ($bad -join ' / ')
  $said = Invoke-Try @{ At = 5; Happens = { $desk.Said = 'launcher'; Start-Sleep -Milliseconds 50; [Guard].GetField('reason', 'NonPublic, Static').SetValue($null, $null); $fake.At = 0 } }
  Check 'A launcher alone does not' ($said -ceq 'Réussi') $said

  # The player's word.
  $checking = { Ask-Fake 'latest.json'; $fake.Update.checking = $true }
  $bad = Test-Ends '^Raté : .*\[dit par toi\]$' ([ordered]@{
      'the check, asked and never over' = @{ Says = '1'; Do = @{ 1 = $checking }; Steps = 1 }
      'the offer' = @{ Says = 'vu 1'; Steps = 1 }
      'the refusal' = @{ Says = 'vu 2'; Steps = 2 }
      'the installation, sent and never over' = @{ Says = '3'; Do = @{ 3 = { Ask-Fake 'setup.exe' } }; Steps = 3 }
      'the new version' = @{ Says = 'vu 3'; Steps = 3 }
      'the offer, while it is read' = @{ Slip = @('update_state', 1, 0, 'N'); Steps = 1 }
      'the refusal, while it is read' = @{ Slip = @('update_state', 2, 1, 'N'); Steps = 2 }
      'the new version, while the history is read' = @{ Slip = @('history', 3, 2, 'N'); Steps = 3 }
      'an Enter pressed too early, then N' = @{ Slip = @('update_state', 1, 0, 'Enter'); Says = 'vu 1'; Steps = 1 }
    })
  Check 'N is a failure once the update was tried, even pressed while the script reads' (-not $bad) ($bad -join ' / ')
  $down = { $server.HasExited = $true }
  $bad = Test-Ends '^Pas concluant' ([ordered]@{
      'nothing asked at 1' = @{ Says = '1'; Do = @{ 1 = { } }; Steps = 1 }
      'nothing tried at 2' = @{ Says = '2'; Do = @{ 2 = { } }; Steps = 2 }
      'nothing sent at 3' = @{ Says = '3'; Do = @{ 3 = { } }; Steps = 3 }
      'the server down, then N' = @{ Says = '1'; Do = @{ 1 = $down }; Steps = 1 }
      'the server down during the check, then N' = @{ Says = '1'; Do = @{ 1 = { & $checking; & $down } }; Steps = 1 }
      'the server down after the offer, then N' = @{ Says = 'vu 1'; Do = @{ 1 = { & $clicks[1]; & $down } }; Steps = 1 }
      'outside of a question' = @{ Slip = @('history', 2, 2, 'N'); Steps = 2 }
      'after the last answer' = @{ Slip = @('apps', 3, 3, 'N'); Steps = 3 }
    })
  Check 'Without a try, or without its server, N says nothing of the update, and there is no success' (-not $bad) ($bad -join ' / ')
  $bad = Test-Ends 'serveur' ([ordered]@{ 'at 1' = @{ Do = @{ 1 = $down } }; 'at 2' = @{ Do = @{ 2 = $down } }; 'at 3' = @{ Do = @{ 3 = $down } } })
  Check 'A server that is down ends each wait by itself' (-not $bad) ($bad -join ' / ')
  $said = Invoke-Try @{ Slip = @('update_state', 1, 0, 'Enter') }
  Check 'An Enter pressed too early changes nothing' ($said -ceq 'Réussi') $said

  # What the script reads for certain.
  $offer = { param($version, $notes, $failure) & $clicks[1]; $fake.Update.offer = @{ version = $version; notes = $notes }; $fake.Update.failure = $failure }
  $bad = Test-Ends '^Raté : .*\[lu par le script\]' ([ordered]@{
      'a failed check over an old offer' = @{ Do = @{ 1 = { & $offer '9.0.5' $tryNotes 'GitHub ne répond pas.' } }; Steps = 1 }
      'a failed check over the right offer' = @{ Do = @{ 1 = { & $offer '9.1.0' $tryNotes 'GitHub ne répond pas.' } }; Steps = 1 }
      'another version' = @{ Do = @{ 1 = { & $offer '9.0.5' $tryNotes } }; Steps = 1 }
      'other notes' = @{ Do = @{ 1 = { & $offer '9.1.0' @('Autre chose') } }; Steps = 1 }
      'nothing new' = @{ Do = @{ 1 = { & $clicks[1]; $fake.Update.phase = @{ kind = 'upToDate' } } }; Steps = 1 }
      'another refusal' = @{ Do = @{ 2 = { $fake.Update.failure = 'GitHub ne répond pas.' } }; Steps = 2 }
      'a download during the game' = @{ Do = @{ 2 = { Ask-Fake 'setup.exe' } }; Steps = 2 }
      'a download with the refusal' = @{ Do = @{ 2 = { & $clicks[2]; Ask-Fake 'setup.exe' } }; Steps = 2 }
      'refused for real' = @{ Do = @{ 3 = { Ask-Fake 'setup.exe'; $fake.Update.failure = 'L''installation s''est arrêtée avant de commencer.' } }; Steps = 3 }
      'never open again' = @{ Do = @{ 3 = { Ask-Fake 'setup.exe'; $fake.Looks = @(, $goes) } }; Steps = 3 }
      'the old version again' = @{ Change = { $fake.Version = '9.0.0' } }
      'another version for Windows' = @{ Change = { Set-ItemProperty $entry DisplayVersion '9.0.0' } }
      'two of them' = @{ Change = { $fake.Apps += Start-Fake $installed } }
      'another place' = @{ Change = { $fake.Apps = @(Start-Fake 'ailleurs') } }
      'one millisecond' = @{ Change = { $fake.Sessions[74].ms-- } }
      'one millisecond from one to the other' = @{ Change = { $fake.Sessions[0].ms--; $fake.Sessions[1].ms++ } }
      'a theme lost' = @{ Change = { $fake.Theme = 'light' } }
      'a session lost' = @{ Change = { $fake.Sessions = $fake.Sessions[1..74] } }
      'a startup entry' = @{ Change = { Set-ItemProperty $run $name 'x' } }
    })
  Check 'What contradicts the update is a failure, which is named' (-not $bad) ($bad -join ' / ')
  Remove-ItemProperty $run $name -ErrorAction SilentlyContinue

  # What says nothing of the update.
  $bad = Test-Ends '^Pas concluant' ([ordered]@{
      'a page that does not answer' = @{ Breaks = 'history' }
      'the server' = @{ Do = @{ 1 = { & $offer '9.0.5' $tryNotes 'GitHub ne répond pas.'; $server.HasExited = $true } } }
      'the game closed by hand' = @{ Do = @{ 2 = { $gameProcess.HasExited = $true; Ask-Fake 'setup.exe' } } }
      'closed by the player' = @{ Do = @{ 1 = { $fake.App.HasExited = $true } } }
      'startup on before' = @{ Startup = 'on' }
      'startup turned on after' = @{ Change = { $fake.Startup = 'on' } }
      'a click too early on the offer' = @{ Do = @{ 1 = { & $clicks[1]; Ask-Fake 'setup.exe'; $fake.Update.phase = @{ kind = 'downloading' } } }; Steps = 1 }
      'a click before the game' = @{ Early = { Ask-Fake 'setup.exe' }; Steps = 1 }
      'another check that fails during the game' = @{ Do = @{ 2 = { Ask-Fake 'latest.json'; $fake.Update.failure = 'GitHub ne répond pas.' } }; Steps = 2 }
      'Windows that does not say what runs' = @{ Do = @{ 2 = { $fake.Update.failure = 'Windows ne dit pas si un jeu est ouvert, la mise à jour attend.' } }; Steps = 2 }
      'a click once the game is closed' = @{ Late = { Ask-Fake 'setup.exe'; $fake.Update.phase = @{ kind = 'downloading' } }; Steps = 2 }
      'quit from its icon at the last step' = @{ Do = @{ 3 = $goes }; Steps = 3 }
      'quit, then opened by hand' = @{ Do = @{ 3 = { & $goes; $fake.Apps = @(Start-Fake $installed) } }; Steps = 3 }
      'refused before anything was sent' = @{ Do = @{ 3 = { $fake.Update.failure = 'La copie de tes données n''a pas pu être faite.' } }; Steps = 3 }
      'refused for a game or by Windows' = @{ Do = @{ 3 = { Ask-Fake 'setup.exe'; $fake.Update.failure = 'Windows n''a pas lancé l''installation.' } }; Steps = 3 }
      'cancelled, before the N that follows' = @{ Says = '3'; Do = @{ 3 = { Ask-Fake 'setup.exe'; $fake.Update.cancelled = $true } }; Steps = 3 }
      'a theme chosen right before the click' = @{ Do = @{ 3 = { $fake.Looks = @({ }, { $fake.Theme = 'light'; Ask-Fake 'setup.exe' }, { }, $goes, $comes) } } }
      'the new one closed by hand' = @{ Change = { $fake.Looks = @({ $fake.Apps = @() }) } }
    })
  Check 'What could not be seen is never one' (-not $bad) ($bad -join ' / ')
  $bad = Test-Ends '^Réussi$' ([ordered]@{
      'the moment between the two' = @{ Do = @{ 3 = { Ask-Fake 'setup.exe'; $fake.Looks = @(, $comes) } } }
      'the setup alone, longer than the patience' = @{ Do = @{ 3 = { $fake.Setup = $true; Ask-Fake 'setup.exe'; $fake.Looks = @($goes) + @({ Start-Sleep -Milliseconds 100 }) * 4 + @({ $fake.Setup = $false; & $comes }) } } }
      'a theme chosen long before the click' = @{ Do = @{ 3 = { $fake.Looks = @({ }, { $fake.Theme = 'light' }, { }, { Ask-Fake 'setup.exe' }, $goes, $comes) } } }
      'a page that goes' = @{ Do = @{ 3 = { Ask-Fake 'setup.exe'; $fake.Breaks = 'update_state'; $fake.Looks = @({ }, { }, $goes, { $fake.Breaks = ''; & $comes }) } } }
    })
  Check 'Nor is a moment that was missed' (-not $bad) ($bad -join ' / ')

  # It never clicks: what it asks of the app only reads, once it is prepared.
  $tree = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot\try.ps1", [ref]$null, [ref]$null)
  $bodies = $tree.EndBlock.Statements | Where-Object { $_.Name -ne 'Open-Try' }
  $calls = $bodies | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.CommandAst] }, $true) }
  $wrong = $calls | Where-Object { $_.GetCommandName() -in 'Click', 'Set-AppTheme', 'Open-Screen', 'Open-Game' -or ($_.GetCommandName() -eq 'Invoke-Page' -and "$_" -notmatch "querySelector\('h1'\) !== null") -or ($_.GetCommandName() -eq 'Invoke-App' -and "$($_.CommandElements[1])" -notin "'update_state'", "'settings'", "'startup'", "'history'") }
  Check 'It never clicks, nor asks the app to do anything' (@($calls).Count -gt 50 -and -not $wrong -and $tree.Extent.Text -notmatch 'PostMessage|SendMessage|Focus|\.click') ($wrong -join ' / ')
} finally {
  Remove-Item -Recurse -Force $work
  Remove-Item -Recurse -Force $registry
}
"`n$failures failure(s)" | Out-Default
exit $failures
