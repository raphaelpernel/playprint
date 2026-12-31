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
#   npm run pass -- -Check                only says whether it could start, and
#                                         everything that is against it: it
#                                         writes nothing
#   npm run pass -- -Clean                removes what a killed pass left, at any
#                                         time, the installed Playprint open or not
#
# One at a time: a second pass, check or cleaning is refused meanwhile. To stop it,
# move the mouse. Each pass has its own dated folder in .validation/pass.
#
# Everything it makes carries its mark, and only that is ever deleted: see
# pass/mark.ps1. It writes no startup entry and no shortcut.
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
$base = [IO.Path]::GetFullPath($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)).TrimEnd('\')
# Every temporary file of the pass, and nothing else.
$work = "$base\travail"
$lock = Enter-Pass
if (-not $lock) { 'Ne démarre pas. Un autre passage, ou son nettoyage, est en cours.'; exit 2 }
# Held until here, or until this process ends, however it ends.
function Exit-Pass([int]$code) { $lock.Dispose(); exit $code }
# Before anything else is loaded: it needs neither the builds nor a quiet PC.
if ($Clean) {
  $testPlaces = Get-TestPlaces
  Invoke-Clean $testPlaces $work
  Exit-Pass $(if (@(Get-Passes $testPlaces) -or (Get-Left $testPlaces $work)) { 1 } else { 0 })
}
. "$PSScriptRoot\harness.ps1"
# Read before the first look at the PC: whoever comes back after that is seen,
# whatever the pass was doing.
$desk = New-Object RealDesk
$since = $desk.LastInput()
. "$PSScriptRoot\setup.ps1"
. "$PSScriptRoot\pass\page.ps1"
foreach ($one in $known.Keys) { . "$PSScriptRoot\pass\$one.ps1" }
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
function Use-EmptyStores { $env:PLAYPRINT_TEST_STORES = $script:stores = "$work\sans-boutique" }
function Use-InventedData {
  $folder = "$work\invente"
  if (Test-There $folder) { Remove-Tree $folder }
  New-Item -ItemType Directory $folder | Out-Null
  & "$tools\invented.exe" $folder | Out-Null
  if ($LASTEXITCODE) { throw 'No invented data' }
  Copy-Item "$folder\playprint.db" "$data\playprint.db"
  $env:PLAYPRINT_TEST_STORES = $script:stores = "$folder\magasins"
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

# Ends what the pass started. A silent setup is left half a minute to finish.
function Close-Own {
  [void][Own]::Close()
  $limit = (Get-Date).AddSeconds(30)
  while ([Own]::Pids().Count -and (Get-Date) -lt $limit) { Start-Sleep -Milliseconds 100; [void][Own]::Close() }
  [Own]::Installing = $false
  [void][Own]::Close()
}
# After each block, a stop included: nothing here asks the guard.
function Clear-Test {
  Close-Own
  Clear-Mine $pass (@($testPlaces.Folders) + @($testPlaces.Keys))
}
# Fresh places for one installation, or for the data alone.
function Reset-Test {
  Clear-Test
  [Guard]::Check()
  Add-TestPlaces $pass (Get-PlayerPlaces)
}
# Everything that is against a start. It only looks: `-Check` stops right after.
function Get-Obstacles {
  $setups = @()
  if ('inapp' -in $blocks) { $setups += $tryOld, $tryNew }
  if ('update' -in $blocks) { $setups += $Older, $Old, $New }
  $files = $setups + $game + "$tools\invented.exe" + "$tools\playing.exe"
  if ($blocks | Where-Object { $_ -notin 'inapp', 'update' }) { $files += $app }
  foreach ($file in $files) { if (-not (Test-Path -LiteralPath $file)) { "Il manque un fichier : $file" } }
  foreach ($setup in $setups) { if (Test-Path -LiteralPath $setup) { try { Assert-TestSetup $setup } catch { "Ce n'est pas une installation de test : $setup" } } }
  if ('inapp' -in $blocks) { Get-InappObstacles }
  Get-WebviewRefusal (Get-WebviewPlaces)
  if (Get-Process playprint-test, playprint-test-window -ErrorAction SilentlyContinue) { 'La version de test est déjà ouverte.' }
  if (Test-Port) { "Le port $Port est déjà pris." }
  if (@(Get-Passes $testPlaces)) { "Un passage a été coupé avant sa fin. Lance d'abord : npm run pass -- -Clean" }
  else {
    Get-SpotRefusal $testPlaces (Get-PlayerPlaces)
    $link = Get-LinkAbove $work
    if ($link) { "Ce dossier mène ailleurs : $link" }
    if (Test-There $work) { "Le dossier de travail est déjà pris, et reste tel quel : $work" }
  }
  $playing = if (Test-Path -LiteralPath "$tools\playing.exe") { "$(& "$tools\playing.exe")" }
  $last = $desk.LastInput()
  # Someone who touched something during these looks is there now.
  $quiet = if ($last -eq $since) { ($desk.Now() - $since) / 1000 } else { 0 }
  Get-Refusals $playing ([Win]::FullScreen()) $quiet (Get-PlayerProcesses)
}

$seconds = ($blocks | ForEach-Object { $known[$_] } | Measure-Object -Sum).Sum
"Passage : $($blocks -join ', '). Durée prévue : environ $([Math]::Ceiling($seconds / 60)) minutes."
$obstacles = @(Get-Obstacles)
if ($obstacles) { 'Ne démarre pas.'; $obstacles | ForEach-Object { "- $_" }; Exit-Pass 2 }
if ($onlyCheck) { "Rien ne s'y oppose. Rien n'a été ouvert ni écrit."; Exit-Pass 0 }

[Own]::Begin()
# Twice what is announced is not a slow PC any more.
try { [Guard]::Start($desk, [Math]::Min(2 * $seconds, 720), $since) } catch { "Ne démarre pas. $_"; Exit-Pass 3 }
$total = [Diagnostics.Stopwatch]::StartNew()
$stopped = $pass = $player = $null
$kept = $env:TEMP, $env:TMP
$Out = "$base\$((Get-Date).ToString('yyyy-MM-dd HH.mm.ss'))"
$report = "$Out\rapport.txt"
New-Item -ItemType Directory $Out | Out-Null
try {
  $player = Get-PlayerState (Get-PlayerPlaces) (Get-PlayerProcesses)
  Write-Line "Le Playprint installé, avant : $(Write-PlayerState $player)"
  [Guard]::Check()
  $pass = New-Pass $testPlaces $work
  Add-Place $pass $work
  New-Item -ItemType Directory "$work\temporaire", "$work\sans-boutique" | Out-Null
  Clear-TestEnvironment
  # What the setups, the app and Windows' own tools put aside goes there. The
  # invented stores are set for good: whatever starts from here has them.
  $env:TEMP = $env:TMP = "$work\temporaire"
  Use-EmptyStores
  foreach ($current in $blocks) {
    Write-Line "`r`n--- $current"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    New-Item -ItemType Directory "$Out\$($folders[$current])" | Out-Null
    try { Reset-Test; & "Test-$current" }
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
  Close-Own
  # After a stop it is already done, and the person is using the PC.
  $given = [bool][Guard]::Reason -or [Own]::GiveBack()
  $env:TEMP, $env:TMP = $kept
  if ($pass) { Close-Pass $pass }
  $left = @(Get-Leftovers $testPlaces $pass $work)
  Write-Line "`r`n--- fin"
  Check 'Rien ne reste de la version de test, fichiers temporaires compris' (-not $left)
  foreach ($one in $left) { Write-Line "      $one" }
  if ($player) {
    $after = Get-PlayerState (Get-PlayerPlaces) (Get-PlayerProcesses)
    Write-Line "      Le Playprint installé, après : $(Write-PlayerState $after)"
    $changed = Compare-PlayerState $player $after
    Check "Le Playprint installé n'a pas bougé" (-not $changed) ($changed -join ', ')
  }
  if (-not $given) { Write-Line '      Windows n''a pas rendu le premier plan à la fenêtre d''avant.' }
}
if ($stopped) { Write-Line "ARRÊTÉ : $stopped" }
if ($pass -and (Test-There $pass.Journal)) { Write-Line 'Pour enlever ce qui reste : npm run pass -- -Clean' }
Write-Line ("{0} échec(s), {1:n0} s. Rapport : $report" -f $failures, $total.Elapsed.TotalSeconds)
Exit-Pass $(if ($stopped) { 3 } elseif ($failures) { 1 } else { 0 })
