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
# The pages a player sees, answered through messages to their own buttons.
function Find-Control([IntPtr]$dialog, [string]$text) {
  $automation::FromHandle($dialog).FindAll('Descendants', $everything) |
    Where-Object { $_.Current.Name.Replace('&', '') -like $text -and $_.Current.NativeWindowHandle } | Select-Object -First 1
}
function Push-Control([IntPtr]$dialog, [string]$text) {
  $control = Wait-For { Find-Control $dialog $text } 15
  if (-not $control) { throw "Assistant: no '$text'" }
  [void][Win]::PostMessage([IntPtr]$control.Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 700
}
function Install-WithPages([string]$setup) {
  $run = Start-Process $setup -PassThru
  $dialog = Wait-For { [Win]::Find($run.Id, '#32770', $true) } 15
  Push-Control $dialog 'Suivant*'
  $default = Wait-For { Find-Control $dialog 'Désinstaller avant*' }
  Check 'The assistant sees the older version' ([bool]$default)
  Push-Control $dialog 'Ne pas désinstaller*'
  [Win]::Shot($dialog, "$Out\assistant-mise-a-jour.png")
  # Folder, installation: each page has one button to go on, once it is ready.
  $limit = (Get-Date).AddSeconds(30)
  while (-not (Find-Control $dialog 'Lancer*') -and (Get-Date) -lt $limit) {
    $next = Find-Control $dialog 'Installer'
    if (-not $next) { $next = Find-Control $dialog 'Suivant*' }
    if ($next -and $next.Current.IsEnabled) { [void][Win]::PostMessage([IntPtr]$next.Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero) }
    Start-Sleep -Milliseconds 700
  }
  # The last page offers to start the app: not here, it would lose its test stores.
  Push-Control $dialog 'Lancer*'
  # A click message is ignored while the assistant is not the active window: this
  # is the command its main button (1) sends.
  if (-not (Find-Control $dialog 'Fermer')) { throw "Assistant: no 'Fermer'" }
  [void][Win]::PostMessage($dialog, 0x111, [IntPtr]1, [IntPtr]::Zero)
  if (-not $run.WaitForExit(10000)) {
    [Win]::Shot($dialog, "$Out\assistant-bloque.png")
    $controls = $automation::FromHandle($dialog).FindAll('Descendants', $everything) | ForEach-Object { "$($_.Current.ClassName) [$($_.Current.Name)] $($_.Current.AutomationId) $($_.Current.IsEnabled)" }
    throw "The assistant is still open: $($controls -join '; ')"
  }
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
  foreach ($current in $State) {
    "--- update with the app $current"
    Install-Setup $Old
    Check 'The old version is installed' ((Get-ItemProperty $entry).DisplayVersion -eq '0.1.0')
    New-Item -ItemType Directory -Force $data | Out-Null
    Copy-Item "$PSScriptRoot\..\crates\playprint-core\tests\data\lot-1.db" "$data\playprint.db"
    $process = Start-App
    [void](Invoke-Page "window.__TAURI_INTERNALS__.invoke('add_game', { name: 'Jeu de test', path: '$($game -replace '\\', '\\')' })")
    $before = Get-Overview
    Check 'It holds games and hours' ($before.games.Count -eq 4 -and $before.totalMs -gt 0) "$($before.games.Count) games, $($before.recent.Count) sessions, $($before.totalMs) ms"
    if ($current -ne 'running') { $process | Stop-Process -Force; $process.WaitForExit() }

    if ($current -eq 'assistant') { Install-WithPages $New } else { Install-Setup $New }
    $process.Refresh()
    if ($current -eq 'running') { Check 'The app is closed by the setup' $process.HasExited }
    $version = (Get-ItemProperty $entry).DisplayVersion
    $entries = @(Get-ChildItem "HKCU:\$uninstall" | Where-Object PSChildName -like "$name*").Count
    Check 'One installation, updated in place' ($version -ne '0.1.0' -and $entries -eq 1 -and (Get-Shortcuts).Count -le 2) $version
    $process = Start-App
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
  foreach ($place in $data, $roaming, $stores) { if (Test-Path $place) { Remove-Item -Recurse -Force $place } }
}
$left = @($places | Where-Object { Test-Path $_ }) + @(Get-Shortcuts | ForEach-Object FullName)
Check 'Nothing is left on this PC' (-not $left) ($left -join ', ')
Check "The player's own installation did not move" ((Get-Installed) -eq $own)
"`n$failures failure(s)"
exit $failures
