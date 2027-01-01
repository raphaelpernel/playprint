# Updates a test installation of lot 1 (0.1.0) to the current version, with the
# app closed, running, and through the pages of the assistant, and checks that
# nothing is lost. About a minute, no mouse.
#
#   npm run app:setup:test
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/validate-update.ps1 -Old <0.1.0 test setup>
#
# Both setups must be the "Playprint Test" identity: its own name, publisher,
# identifier, install folder, data folder and registry keys. The installed
# Playprint is only looked at from outside, to prove it did not move.
# The old one is made from commit 088b122, with "bundle": { "publisher":
# "Playprint Test" } added to its tauri.test.conf.json.
param([Parameter(Mandatory)][string]$Old, [string]$New, [string]$Out, [int]$Port = 9334,
  [ValidateSet('closed', 'assistant', 'running')][string[]]$State = @('closed', 'assistant', 'running'))
if (-not $Out) { $Out = "$PSScriptRoot\..\.validation" }
if (-not $New) { $New = (Get-Item "$PSScriptRoot\..\target\release\bundle\nsis\Playprint Test_*_x64-setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName }
. "$PSScriptRoot\harness.ps1"
. "$PSScriptRoot\setup.ps1"
foreach ($place in $places) { if (Test-Path $place) { throw "Already there, left as it is: $place" } }
Assert-TestSetup $Old
Assert-TestSetup $New
# A test setup only writes in the folder of a pass, and looks for its mark:
# `REFUSE_OUTSIDE_PASS` in installer/hooks.nsh.
$pass = New-Pass ([IO.Path]::GetFullPath("$PSScriptRoot\..\.validation\pass"))
$install = "$pass\programme"
$app = $installed = "$install\playprint-test.exe"
$env:PLAYPRINT_TEST_FOLDER = $install

# What Windows shows of the player's own installation. Its data is not opened.
function Get-Installed {
  $own = Get-ItemProperty "HKCU:\$uninstall\Playprint" -ErrorAction SilentlyContinue
  $file = Get-Item "$env:LOCALAPPDATA\Playprint\playprint.exe" -ErrorAction SilentlyContinue
  $running = @(Get-Process playprint -ErrorAction SilentlyContinue | ForEach-Object Id) -join ','
  "$($own.DisplayVersion)|$($file.Length)|$($file.LastWriteTimeUtc.Ticks)|$running"
}
Initialize-Test
$own = Get-Installed
try {
  foreach ($current in $State) {
    "--- update with the app $current"
    Install-Setup $Old
    Check 'The old version is installed' ((Get-ItemProperty $entry).DisplayVersion -eq '0.1.0')
    New-Item -ItemType Directory -Force $data | Out-Null
    Copy-Item "$PSScriptRoot\..\crates\playprint-core\tests\data\lot-1.db" "$data\playprint.db"
    $process = Open-App $app
    [void](Invoke-Page "window.__TAURI_INTERNALS__.invoke('add_game', { name: 'Jeu de test', path: '$($game -replace '\\', '\\')' })")
    $before = Get-Overview
    Check 'It holds games and hours' ($before.games.Count -eq 4 -and $before.totalMs -gt 0) "$($before.games.Count) games, $($before.recent.Count) sessions, $($before.totalMs) ms"
    if ($current -ne 'running') { $process | Stop-Process -Force; $process.WaitForExit() }

    if ($current -eq 'assistant') { Install-WithPages $New } else { Install-Setup $New }
    $process.Refresh()
    if ($current -eq 'running') { Check 'The app is closed by the setup' $process.HasExited }
    $version = (Get-ItemProperty $entry).DisplayVersion
    $entries = Get-EntryCount
    Check 'One installation, updated in place' ($version -ne '0.1.0' -and $entries -eq 1 -and (Get-Shortcuts).Count -le 2) $version
    $process = Open-App $app
    $after = Get-Overview
    Check 'Same games, sessions and hours' ((Get-Kept $after) -eq (Get-Kept $before)) "$($after.games.Count) games, $($after.recent.Count) sessions, $($after.totalMs) ms"
    Check 'The data was copied before it changed' (Test-Path "$data\playprint.v1.bak")
    & node "$PSScriptRoot\page.mjs" $Port shot "$Out\mise-a-jour-$current.png"
    $process | Stop-Process -Force
    $process.WaitForExit()
    Start-Sleep 2

    if ($current -ne 'running') {
      Uninstall-App '/S'
      Check 'Uninstalled, the data stays' (-not (Test-Path $install) -and -not (Test-Path $entry) -and (Get-Shortcuts).Count -eq 0 -and (Test-Path "$data\playprint.db"))
      Remove-TestData
    } else {
      Uninstall-App '/S', '/DELETEAPPDATA'
      Check 'Uninstalled with the option that deletes the data' (-not (Test-Path $data))
    }
  }
} finally {
  Get-Process | Where-Object { $_.Path -eq (Resolve-Path $New).Path } | Stop-Process -Force
  Stop-Test
  Start-Sleep 1
  if (Test-Path "$install\uninstall.exe") { Uninstall-App '/S', '/DELETEAPPDATA' }
  # Nothing of this was here before: the guard above made sure of it.
  foreach ($place in $data, $roaming, $stores) { if (Test-There $place) { Remove-Tree $place } }
  Remove-Place $pass $pass
}
$left = @(@($places) + $pass | Where-Object { Test-Path $_ }) + @(Get-Shortcuts | ForEach-Object FullName)
Check 'Nothing is left on this PC' (-not $left) ($left -join ', ')
Check "The player's own installation did not move" ((Get-Installed) -eq $own)
"`n$failures failure(s)"
exit $failures
