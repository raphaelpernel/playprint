# Updates a test installation of lot 1 (0.1.0) to the current version, closed
# then running, and checks that nothing is lost. Under a minute, no mouse.
#
#   npm run app:setup:test
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/validate-update.ps1 -Old <0.1.0 test setup>
#
# Both setups must be the "Playprint Test" identity: its own name, publisher,
# identifier, install folder, data folder and registry keys. The installed
# Playprint is only looked at from outside, to prove it did not move.
# The old one is made from commit 088b122, with "bundle": { "publisher":
# "Playprint Test" } added to its tauri.test.conf.json.
param([Parameter(Mandatory)][string]$Old, [string]$New, [string]$Out, [int]$Port = 9334)
if (-not $Out) { $Out = "$PSScriptRoot\..\.validation" }
if (-not $New) { $New = (Get-Item "$PSScriptRoot\..\target\release\bundle\nsis\Playprint Test_*_x64-setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName }
. "$PSScriptRoot\harness.ps1"

$name = 'Playprint Test'
$install = "$env:LOCALAPPDATA\$name"
$roaming = "$env:APPDATA\fr.playprint.desktop.test"
$uninstall = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
$entry = "HKCU:\$uninstall\$name"
$memory = "HKCU:\Software\$name"
$app = "$install\playprint-test.exe"
$places = $install, $data, $roaming, $entry, $memory

foreach ($setup in $Old, $New) {
  $product = (Get-Item $setup).VersionInfo.ProductName
  if ("$product".Trim() -ne $name) { throw "Not a test setup: $setup [$product]" }
}
foreach ($place in $places) { if (Test-Path $place) { throw "Already there, left as it is: $place" } }

function Get-Shortcuts {
  @(Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs", ([Environment]::GetFolderPath('Desktop')) -Recurse -Filter "$name*.lnk" -ErrorAction SilentlyContinue)
}
# What Windows shows of the player's own installation. Its data is not opened.
function Get-Installed {
  $own = Get-ItemProperty "HKCU:\$uninstall\Playprint" -ErrorAction SilentlyContinue
  $file = Get-Item "$env:LOCALAPPDATA\Playprint\playprint.exe" -ErrorAction SilentlyContinue
  $running = @(Get-Process playprint -ErrorAction SilentlyContinue | ForEach-Object Id) -join ','
  "$($own.DisplayVersion)|$($file.Length)|$($file.LastWriteTimeUtc.Ticks)|$running"
}
function Install-Setup([string]$setup) {
  $run = Start-Process $setup '/S' -PassThru -Wait
  if ($run.ExitCode) { throw "Setup: exit code $($run.ExitCode)" }
}
function Uninstall-App([string[]]$options) {
  Start-Process "$install\uninstall.exe" $options -Wait
  # The uninstaller goes on from a copy of itself.
  [void](Wait-For { -not (Test-Path $install) -and -not (Test-Path $entry) } 15)
}
function Get-Kept($overview) {
  $games = $overview.games | Sort-Object id | ForEach-Object { "$($_.id)|$($_.name)|$($_.path)|$($_.totalMs)|$($_.sessions)" }
  $sessions = $overview.recent | Sort-Object id | ForEach-Object { "$($_.id)|$($_.game)|$($_.startUtcMs)|$($_.durationMs)" }
  (@($overview.totalMs) + $games + $sessions) -join "`n"
}

Initialize-Test
$own = Get-Installed
try {
  foreach ($state in 'closed', 'running') {
    "--- update with the app $state"
    Install-Setup $Old
    Check 'The old version is installed' ((Get-ItemProperty $entry).DisplayVersion -eq '0.1.0')
    New-Item -ItemType Directory -Force $data | Out-Null
    Copy-Item "$PSScriptRoot\..\crates\playprint-core\tests\data\lot-1.db" "$data\playprint.db"
    $process = Start-App
    [void](Invoke-Page "window.__TAURI_INTERNALS__.invoke('add_game', { name: 'Jeu de test', path: '$($game -replace '\\', '\\')' })")
    $before = Get-Overview
    Check 'It holds games and hours' ($before.games.Count -eq 4 -and $before.totalMs -gt 0) "$($before.games.Count) games, $($before.recent.Count) sessions, $($before.totalMs) ms"
    if ($state -eq 'closed') { $process | Stop-Process -Force; $process.WaitForExit() }

    Install-Setup $New
    $process.Refresh()
    Check 'The app is closed by the setup' $process.HasExited
    $version = (Get-ItemProperty $entry).DisplayVersion
    $entries = @(Get-ChildItem "HKCU:\$uninstall" | Where-Object PSChildName -like "$name*").Count
    Check 'One installation, updated in place' ($version -ne '0.1.0' -and $entries -eq 1 -and (Get-Shortcuts).Count -le 2) $version
    $process = Start-App
    $after = Get-Overview
    Check 'Same games, sessions and hours' ((Get-Kept $after) -eq (Get-Kept $before)) "$($after.games.Count) games, $($after.recent.Count) sessions, $($after.totalMs) ms"
    Check 'The data was copied before it changed' (Test-Path "$data\playprint.v1.bak")
    & node "$PSScriptRoot\page.mjs" $Port shot "$Out\mise-a-jour-$state.png"
    $process | Stop-Process -Force
    $process.WaitForExit()
    Start-Sleep 2

    if ($state -eq 'closed') {
      Uninstall-App '/S'
      Check 'Uninstalled, the data stays' (-not (Test-Path $install) -and -not (Test-Path $entry) -and (Get-Shortcuts).Count -eq 0 -and (Test-Path "$data\playprint.db"))
      Remove-TestData
    } else {
      Uninstall-App '/S', '/DELETEAPPDATA'
      Check 'Uninstalled with the option that deletes the data' (-not (Test-Path $data))
    }
  }
} finally {
  Stop-Test
  Start-Sleep 1
  if (Test-Path "$install\uninstall.exe") { Uninstall-App '/S', '/DELETEAPPDATA' }
  # Nothing of this was here before: the guard above made sure of it.
  foreach ($place in $data, $roaming, $stores) { if (Test-Path $place) { Remove-Item -Recurse -Force $place } }
}
$left = @($places | Where-Object { Test-Path $_ }) + @(Get-Shortcuts | ForEach-Object FullName)
Check 'Nothing is left on this PC' (-not $left) ($left -join ', ')
Check "The player's own installation did not move" ((Get-Installed) -eq $own)
"`n$failures failure(s)"
exit $failures
