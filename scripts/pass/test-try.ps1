# The try with the player, from its first line to its last, with an invented app, player
# and server: no window, no setup, no click, and nothing of an installed Playprint is
# written. Part of `npm test`.
. "$PSScriptRoot\..\harness.ps1"
. "$PSScriptRoot\..\setup.ps1"
. "$PSScriptRoot\update.ps1"
. "$PSScriptRoot\try.ps1"
$work = New-Item -ItemType Directory "$env:TEMP\playprint-try-$PID"
$entry = "HKCU:\Software\playprint-try-$PID"
$installed = "$work\app.exe"
$testPlaces = Get-TestPlaces
Copy-Item "$env:SystemRoot\System32\PING.EXE" $installed

# What the script would ask of Windows, of the app and of the player.
function Get-SourceRefusal { }
function Use-InventedData { }
function Invoke-Quietly { 0 }
function Open-App { New-App }
function New-App { $one = Start-Process $installed '-n 60 127.0.0.1' -NoNewWindow -PassThru -RedirectStandardOutput "$work\$([guid]::NewGuid()).txt"; $null = $one.Handle; $one }
function Start-Server([string]$how) { $fake.Server = $how; $fake.Starts++; $fake.Asked = @('latest.json') }
function Stop-Server { $fake.Server = 'stopped' }
function Get-Asked { $fake.Asked }
function Start-Game { $fake.Game = $true }
function Close-Game { $fake.Game = $false }
function Get-Playing { $fake.Playing }
function Get-PlayerProcesses { $fake.Installed }
function Get-Setups { if ($fake.Apps -gt 1) { 1 } }
function Test-Shown { $true }
function Get-EntryCount { 1 }
function Get-Overview { [pscustomobject]@{ active = $true; paused = $false; detecting = $false; nickname = 'Essai'; firstLaunch = $null; status = @{ kind = 'waiting' }; games = @(); recent = @(); totalMs = $fake.Hours } }
function Invoke-App([string]$command) {
  if ($command -eq 'settings') { return [pscustomobject]@{ theme = 'dark'; coverDownload = $false; version = (Get-ItemProperty $entry).DisplayVersion } }
  if ($command -ne 'update_state') { return 'off' }
  $why = if ($fake.Game) { 'Jeu de test est ouvert.' } else { @{ forged = "Le fichier reçu n'est pas une version authentique de Playprint."; early = "L'installation s'est arrêtée avant de commencer." }[$fake.Server] }
  [pscustomobject]@{ failure = $why; checking = $false; automatic = $false; phase = @{ kind = 'available' }; outcome = @{ kind = 'updated'; version = '9.1.0' } }
}
# From the fourth server on, the player has clicked: the app goes, then another comes.
function Get-TestApps {
  if ($fake.Starts -lt 4) { return $process }
  switch (++$fake.Apps) {
    1 { $process }
    2 { $process | Stop-Process -Force; [void]$process.WaitForExit(3000) }
    3 { Set-ItemProperty $entry DisplayVersion '9.1.0'; $fake.Hours += $fake.Lost; $fake.Next = New-App }
  }
  if ($fake.Next) { $fake.Next }
}
# Enter, now and then, as someone who reads. `Press` are pressed at their turn.
function Read-Key {
  $turn = ++$fake.Turn
  if ($turn -gt 50) { throw 'It waits for something that never comes.' }
  if ($fake.Press[$turn]) { return $fake.Press[$turn] }
  if ($turn % 3 -eq 0) { New-Object ConsoleKeyInfo ([char]13), 'Enter', $false, $false, $false }
}
$stopKey = New-Object ConsoleKeyInfo ([char]3), 'C', $false, $false, $true
$noKey = New-Object ConsoleKeyInfo 'n', 'N', $false, $false, $false
function Write-Line([string]$text) { $fake.Said += $text }
function Write-Host { }
function Note([string]$what, [bool]$ok, [string]$detail = '') { if (-not $ok) { $script:failures++ }; '{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" }) | Out-Default }
function Check([string]$what, [bool]$ok) { $fake[$(if ($ok) { 'Good' } else { 'Bad' })] += $what }
function Invoke-Try([hashtable]$change) {
  $script:fake = @{ Server = ''; Starts = 0; Asked = @(); Game = $false; Playing = 'nobody'; Installed = @(); Apps = 0; Next = $null; Hours = 5; Lost = 0; Turn = 0; Press = @{}; Said = @(); Good = @(); Bad = @(); Error = '' }
  foreach ($one in $change.Keys) { $fake[$one] = $change[$one] }
  $script:looked = $null
  New-Item -Force $entry | Out-Null
  Set-ItemProperty $entry DisplayVersion '9.0.0'; Set-ItemProperty $entry UninstallString "`"$install\uninstall.exe`""
  # Forgets the stop of the time before.
  [Guard].GetField('reason', 'NonPublic, Static').SetValue($null, $null)
  try { Test-Try } catch { $fake.Error = "$_" }
  foreach ($one in $process, $fake.Next) { if ($one -and -not $one.HasExited) { $one | Stop-Process -Force; [void]$one.WaitForExit(3000) } }
}
$failures = 0
try {
  Invoke-Try @{}
  $turns = $fake.Turn
  Note 'The try goes from the offer to the new version' (-not $fake.Error -and -not $fake.Bad -and $fake.Good.Count -ge 20 -and $fake.Starts -eq 4 -and $fake.Server -eq 'stopped' -and -not $fake.Game) "$($fake.Error) $($fake.Bad -join ', ') $($fake.Good.Count) checks"
  $order = $fake.Said -match '^\s*\d\. ' | ForEach-Object { $_.Trim().Substring(0, 2) }
  Note 'One step at a time, each with what must be seen' (($order -join ' ') -eq '1. 2. 3. 4. 5. 6. 7. 8.' -and @($fake.Said -match 'Tu dois voir : \S').Count -eq 8) ($order -join ' ')

  # Ctrl+C, at any moment.
  $bad = foreach ($turn in 1, 4, [int]($turns / 2), ($turns - 1)) {
    Invoke-Try @{ Press = @{ $turn = $stopKey } }
    if ([Guard]::Reason -notmatch 'demandé' -or $fake.Server -ne 'stopped' -or -not $(try { [void][Guard]::Run({ 1 }); $false } catch { $true })) { "$turn of $turns" }
  }
  Note 'Ctrl+C stops it at any moment, and nothing starts afterwards' (-not $bad) ($bad -join ', ')
  $bad = foreach ($one in @{ Playing = 'game' }, @{ Playing = 'unknown' }, @{ Playing = '' }, @{ Installed = @(7) }) {
    Invoke-Try $one
    if (-not [Guard]::Reason -or $fake.Starts -gt 1) { "$($one.Values)" }
  }
  Note 'A game that is open, or the installed Playprint, stops it' (-not $bad) ($bad -join ', ')
  Invoke-Try @{ Playing = 'launcher' }
  Note 'A launcher alone does not' (-not [Guard]::Reason -and -not $fake.Bad)
  Invoke-Try @{ Press = @{ 1 = $noKey } }
  Note 'N says that it did not go as written, and the try goes on' ($fake.Bad.Count -eq 1 -and -not $fake.Error -and $fake.Starts -eq 4) ($fake.Bad -join ', ')
  Invoke-Try @{ Lost = -1 }
  Note 'One millisecond that is lost is seen' ("$($fake.Bad)" -match '^Pareil qu.avant : heures') ($fake.Bad -join ', ')

  # It never clicks: what it asks of the app only reads, once it is prepared.
  $tree = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot\try.ps1", [ref]$null, [ref]$null)
  $bodies = $tree.EndBlock.Statements | Where-Object { $_.Name -ne 'Open-Try' }
  $asked = $bodies | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.CommandAst] }, $true) }
  $wrong = $asked | Where-Object { $_.GetCommandName() -in 'Click', 'Invoke-Page', 'Set-AppTheme', 'Open-Screen', 'Open-Game' -or ($_.GetCommandName() -eq 'Invoke-App' -and "$($_.CommandElements[1])" -notin "'update_state'", "'settings'", "'startup'") }
  Note 'It never clicks, nor asks the app to do anything' ($asked.Count -gt 50 -and -not $wrong -and $tree.Extent.Text -notmatch 'PostMessage|SendMessage|Focus|\.click') ($wrong -join ' / ')
} finally {
  Get-Process app -ErrorAction SilentlyContinue | Where-Object Path -eq $installed | Stop-Process -Force
  Start-Sleep -Milliseconds 300
  Remove-Item -Recurse -Force $work
  Remove-Item -Recurse -Force $entry
}
"`n$failures failure(s)" | Out-Default
exit $failures
