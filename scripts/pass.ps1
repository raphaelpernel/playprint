# The pass in the real window of lot 3: the real app, under the test identity
# and with invented data, in about ten minutes. It takes the foreground and the
# mouse. As soon as someone uses the mouse or the keyboard, it closes what it
# opened, gives the foreground back and tidies up.
#
#   npm run app:setup:test
#   npm run pass:tools
#   npm run pass                          everything
#   npm run pass -- -Block update,window  some blocks: update, screens,
#                                         counting, window, idle
#   npm run pass -- -Block inapp          an update from the app itself, alone:
#                                         it needs npm run update:build first
#   npm run pass -- -Check                only says whether it could start
#   npm run pass -- -Clean                removes what a killed pass left, at any
#                                         time, the installed Playprint open or not
#
# One at a time: a second pass, check or cleaning is refused meanwhile.
#
# The setups of 0.1.0 and 0.2.0 are made from commits 088b122 and c1503af with
# their test configuration, see validate-update.ps1, and put in .validation/setups.
# The player's own Playprint must be closed: the pass refuses to start otherwise,
# and never closes it. It is only looked at from outside, before and after.
param(
  [string]$Block = 'update,screens,counting,window,idle',
  [string]$Older,
  [string]$Old,
  [string]$New,
  [string]$Out,
  [int]$Port = 9333,
  [switch]$Check,
  [switch]$Clean
)
$onlyCheck = $Check
# Seconds, for what is announced.
$known = [ordered]@{ inapp = 100; update = 190; screens = 120; counting = 80; window = 50; idle = 135 }
$blocks = @($known.Keys | Where-Object { $_ -in $Block.Split(',').Trim() })
$strange = $Block.Split(',').Trim() | Where-Object { $_ -notin $known.Keys }
if ($strange -or -not $blocks) { throw "Unknown block: $strange. Known: $($known.Keys -join ', ')" }

if (-not $Out) { $Out = "$PSScriptRoot\..\.validation\pass" }
if (-not $Old) { $Old = "$PSScriptRoot\..\.validation\setups\Playprint Test_0.2.0_x64-setup.exe" }
if (-not $Older) { $Older = "$PSScriptRoot\..\.validation\setups\Playprint Test_0.1.0_x64-setup.exe" }
$tryFolder = "$PSScriptRoot\..\.validation\update-try"
$tryOld = "$tryFolder\Playprint Test_9.0.0_x64-setup.exe"
$tryNew = "$tryFolder\Playprint Test_9.1.0_x64-setup.exe"
if (-not $New) { $New = "$PSScriptRoot\..\target\release\bundle\nsis\Playprint Test_0.3.0_x64-setup.exe" }
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
. "$PSScriptRoot\pass\place.ps1"
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$lock = Enter-Pass
if (-not $lock) { 'Ne démarre pas. Un autre passage, ou son nettoyage, est en cours.'; exit 2 }
# Held until here, or until this process ends, however it ends.
function Exit-Pass([int]$code) { $lock.Dispose(); exit $code }
# Before anything else is loaded: it needs neither the builds nor a quiet PC.
if ($Clean) {
  $testPlaces = Get-TestPlaces
  Invoke-Clean $testPlaces $Out
  Exit-Pass $(if (Get-Left $testPlaces) { 1 } else { 0 })
}
. "$PSScriptRoot\harness.ps1"
. "$PSScriptRoot\setup.ps1"
. "$PSScriptRoot\pass\page.ps1"
foreach ($one in $known.Keys) { . "$PSScriptRoot\pass\$one.ps1" }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$report = "$Out\rapport.txt"
$tools = "$release\examples"
$testPlaces = Get-TestPlaces
$folders = @{ inapp = 'mise-a-jour-integree'; update = 'mise-a-jour'; screens = 'ecrans'; counting = 'comptage'; window = 'fenetre'; idle = 'repos' }

function Write-Line([string]$text) {
  Write-Host $text
  [IO.File]::AppendAllText($report, "$text`r`n")
}
function Check([string]$what, [bool]$ok, [string]$detail = '') {
  if (-not $ok) { $script:failures++ }
  Write-Line ('{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" }))
}
function Save-Window([string]$called) { [Win]::Shot($window, "$Out\$($folders[$current])\$called.png") }
function Use-EmptyStores {
  $script:stores = "$Out\sans-boutique"
  New-Item -ItemType Directory -Force $script:stores | Out-Null
}
function Use-InventedData {
  $folder = "$Out\invente"
  if (Test-There $folder) { Remove-Tree $folder }
  New-Item -ItemType Directory $folder, $data | Out-Null
  & "$tools\invented.exe" $folder | Out-Null
  if ($LASTEXITCODE) { throw 'No invented data' }
  Copy-Item "$folder\playprint.db" "$data\playprint.db"
  $script:stores = "$folder\magasins"
}
function Start-Game {
  [Guard]::Check()
  $script:gameProcess = Start-Process $game -PassThru
  $shown = Wait-For { [Win]::Find($gameProcess.Id, 'PlayprintTestWindow', $true) }
  if (-not $shown) { throw 'No test window' }
  $shown
}
function Close-Game { $gameProcess | Stop-Process -Force; [void]$gameProcess.WaitForExit(5000) }
function Close-App($process) {
  if (-not $process.HasExited) { $process | Stop-Process -Force; [void]$process.WaitForExit(5000) }
  # Its page ends a moment later, and holds the port until then.
  [void](Wait-For { -not (Test-Port) } 5)
}
function Test-Port { [bool]([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object Port -eq $Port) }

# After each block and at the end, a stop included: nothing here asks the guard.
function Clear-Test {
  [void][Own]::Close()
  $limit = (Get-Date).AddSeconds(30)
  while ([Own]::Pids().Count -and (Get-Date) -lt $limit) { Start-Sleep -Milliseconds 100; [void][Own]::Close() }
  [Own]::Installing = $false
  Clear-Places $testPlaces
}
function Get-Obstacle {
  if ('inapp' -in $blocks) { return "Le bloc inapp est en cours de refonte : il ne démarre pas pour l'instant." }
  $setups = @()
  if ('inapp' -in $blocks) { $setups += $tryOld, $tryNew }
  if ('update' -in $blocks) { $setups += $Older, $Old, $New }
  $files = $setups + $game + "$tools\invented.exe" + "$tools\playing.exe"
  if ('inapp' -in $blocks) { $files += "$tryFolder\Playprint Test_9.1.0_early.exe", "$tryFolder\source.txt" }
  if ($blocks | Where-Object { $_ -notin 'inapp', 'update' }) { $files += $app }
  foreach ($file in $files) {
    if (-not (Test-Path $file)) { return "Il manque un fichier : $file" }
  }
  foreach ($setup in $setups) { Assert-TestSetup $setup }
  if ('inapp' -in $blocks) {
    $why = Get-InappObstacle
    if ($why) { return $why }
  }
  if (Get-Process playprint-test, playprint-test-window -ErrorAction SilentlyContinue) { return 'La version de test est déjà ouverte.' }
  if (Test-Port) { return "Le port $Port est déjà pris." }
  $left = Get-Left $testPlaces
  if ($left) { return "Il reste quelque chose de la version de test : $($left -join ', '). Lance d'abord : npm run pass -- -Clean" }
  Get-Refusal "$(& "$tools\playing.exe")" ([Win]::FullScreen()) (($desk.Now() - $desk.LastInput()) / 1000) (Get-PlayerProcesses)
}

$desk = New-Object RealDesk
$seconds = ($blocks | ForEach-Object { $known[$_] } | Measure-Object -Sum).Sum
"Passage : $($blocks -join ', '). Durée prévue : environ $([Math]::Ceiling($seconds / 60)) minutes."
$obstacle = Get-Obstacle
if ($obstacle) { "Ne démarre pas. $obstacle"; Exit-Pass 2 }
if ($onlyCheck) { 'Rien ne s''y oppose. Rien n''a été ouvert.'; Exit-Pass 0 }

[IO.File]::WriteAllText($report, '')
$player = Get-PlayerState (Get-PlayerPlaces) (Get-PlayerProcesses)
Write-Line "Le Playprint installé, avant : $(Write-PlayerState $player)"
$total = [Diagnostics.Stopwatch]::StartNew()
$stopped = $null
[Own]::Begin()
# Twice what is announced is not a slow PC any more.
[Guard]::Start($desk, [Math]::Min(2 * $seconds, 720))
try {
  foreach ($current in $blocks) {
    Write-Line "`r`n--- $current"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $folder = "$Out\$($folders[$current])"
    if (Test-There $folder) { Remove-Tree $folder }
    New-Item -ItemType Directory $folder | Out-Null
    try { & "Test-$current" }
    catch {
      if ([Guard]::Reason) { throw }
      Check "Le bloc $current va à son terme" $false "$_"
      # Another program came in front: the next blocks would fight with it.
      if ("$_" -match '^INCONCLUSIVE') { throw }
    }
    Clear-Test
    if (Get-PlayerProcesses) { Check "Le Playprint installé n'a pas été lancé pendant ce bloc" $false }
    Write-Line ('      {0:n0} s' -f $clock.Elapsed.TotalSeconds)
  }
} catch {
  $stopped = if ([Guard]::Reason) { [Guard]::Reason } else { "$_" }
} finally {
  [Guard]::Stop()
  Clear-Test
  # After a stop it is already done, and the person is using the PC.
  $given = [bool][Guard]::Reason -or [Own]::GiveBack()
  Clear-Work $Out
  $left = Get-Left $testPlaces
  Write-Line "`r`n--- fin"
  Check 'Rien ne reste de la version de test' (-not $left) ($left -join ', ')
  $after = Get-PlayerState (Get-PlayerPlaces) (Get-PlayerProcesses)
  Write-Line "      Le Playprint installé, après : $(Write-PlayerState $after)"
  $changed = Compare-PlayerState $player $after
  Check "Le Playprint installé n'a pas bougé" (-not $changed) ($changed -join ', ')
  if (-not $given) { Write-Line '      Windows n''a pas rendu le premier plan à la fenêtre d''avant.' }
}
if ($stopped) { Write-Line "ARRÊTÉ : $stopped" }
if ($left) { Write-Line 'Pour enlever ce qui reste : npm run pass -- -Clean' }
Write-Line ("{0} échec(s), {1:n0} s. Rapport : $report" -f $failures, $total.Elapsed.TotalSeconds)
Exit-Pass $(if ($stopped) { 3 } elseif ($failures) { 1 } else { 0 })
