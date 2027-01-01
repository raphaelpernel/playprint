# The pass in the real window of lot 3: the real app, under the test identity
# and with invented data, in about nine minutes. It takes the foreground, never the
# mouse nor the keyboard. As soon as someone uses the mouse or the keyboard, it closes what it
# opened and tidies up. Windows then gives the foreground back by itself.
#
#   npm run app:setup:test
#   npm run pass:tools
#   npm run pass                          everything below, without Internet
#   npm run pass -- -Block update,idle    some blocks: update, screens,
#                                         counting, idle
#   npm run pass -- -Block covers         two covers from Steam: the only block that
#                                         uses the Internet, never by default
#   npm run update:try                    an update from the app itself, with the
#                                         player who clicks: see pass/try.ps1
#   npm run setup:pages                   the pages of the installer, shown to the
#                                         player who clicks: see pass/pages.ps1
#   npm run pass -- -Check                only says whether it could start, and
#                                         everything that is against it: it
#                                         writes nothing
#   npm run pass -- -Clean                removes every pass of this workspace,
#                                         ended or killed, captures included
#
# One at a time: a second pass, check or cleaning is refused meanwhile. To stop it,
# move the mouse. Each pass has its own new folder in .validation/pass, where all it
# makes stays, except three places: see pass/place.ps1.
#
# The setups of 0.1.0 and 0.2.0 are made from commits 088b122 and c1503af with
# their test configuration, and put in .validation/setups. For 088b122, add
# "bundle": { "publisher": "Playprint Test" } to its tauri.test.conf.json first.
# The player's own Playprint must be closed: the pass refuses to start otherwise,
# and never closes it. It is only looked at from outside, before and after.
param(
  [string]$Block = 'update,screens,counting,idle',
  [string]$Older,
  [string]$Old,
  [string]$New,
  [int]$Port = 9333,
  [switch]$Try,
  [switch]$Pages,
  [switch]$Check,
  [switch]$Clean
)
$onlyCheck = $Check
# Seconds, for what is announced.
$known = [ordered]@{ covers = 40; update = 190; screens = 120; counting = 80; idle = 135 }
$blocks = @($known.Keys | Where-Object { $_ -in $Block.Split(',').Trim() })
$strange = $Block.Split(',').Trim() | Where-Object { $_ -notin $known.Keys }
if ($strange -or -not $blocks) { throw "Unknown block: $strange. Known: $($known.Keys -join ', ')" }

if ($Try -and $Pages) { throw '-Try and -Pages: one of them.' }
if ($Try) { $blocks = 'try' }
if ($Pages) { $blocks = 'pages' }
# The player is there, and uses the mouse.
$guided = $Try -or $Pages
if ($Check -and $Clean) { throw '-Check writes nothing and -Clean deletes: ask for one of them.' }
if (-not $Old) { $Old = "$PSScriptRoot\..\.validation\setups\Playprint Test_0.2.0_x64-setup.exe" }
if (-not $Older) { $Older = "$PSScriptRoot\..\.validation\setups\Playprint Test_0.1.0_x64-setup.exe" }
$tryFolder = "$PSScriptRoot\..\.validation\update-try"
$tryOld = "$tryFolder\Playprint Test_9.0.0_x64-setup.exe"
$tryNew = "$tryFolder\Playprint Test_9.1.0_x64-setup.exe"
if (-not $New) { $New = "$PSScriptRoot\..\target\release\bundle\nsis\Playprint Test_0.4.1_x64-setup.exe" }
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
. "$PSScriptRoot\pass\place.ps1"
$base = [IO.Path]::GetFullPath("$PSScriptRoot\..\.validation\pass")
$lock = Enter-Pass
if (-not $lock) { 'Ne démarre pas. Un autre passage, ou son nettoyage, est en cours.'; exit 2 }
# Held until here, or until this process ends, however it ends.
function Exit-Pass([int]$code) { $lock.Dispose(); exit $code }
# Before anything else is loaded: it needs neither the builds nor a quiet PC.
if ($Clean) {
  $said = @(Invoke-Clean (Get-TestPlaces) $base)
  if ($said) { $said } else { 'Rien à enlever.' }
  Exit-Pass $(if ($said -notmatch '^Enlevé') { 1 } else { 0 })
}
. "$PSScriptRoot\harness.ps1"
$seconds = ($blocks | ForEach-Object { $known[$_] } | Measure-Object -Sum).Sum
# Watched before the first look at the PC, until our windows are closed. A minute to
# look, then twice what is announced: more is not a slow PC any more. The player uses
# the mouse when they are guided: another desk watches it, from its first line.
if ($guided) { $desk = New-Object TryDesk "$release\examples\playing.exe" }
else { $desk = New-Object RealDesk; [Guard]::Start($desk, 60 + [Math]::Min(2 * $seconds, 720)) }
. "$PSScriptRoot\setup.ps1"
. "$PSScriptRoot\pass\page.ps1"
foreach ($one in @($known.Keys) + 'try' + 'pages') { . "$PSScriptRoot\pass\$one.ps1" }
$tools = "$release\examples"
$testPlaces = Get-TestPlaces
$folders = @{ 'try' = 'essai'; pages = 'pages'; covers = 'images-steam'; update = 'mise-a-jour'; screens = 'ecrans'; counting = 'comptage'; idle = 'repos' }

function Write-Line([string]$text) {
  Write-Host $text
  [IO.File]::AppendAllText($report, "$text`r`n")
}
function Check([string]$what, [bool]$ok, [string]$detail = '') {
  if (-not $ok) { $script:failures++ }
  Write-Line ('{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'RATÉ' }), $what, $(if ($detail) { " [$detail]" }))
}
function Save-Window([string]$called) { [Win]::Shot($window, "$Out\$($folders[$current])\$called.png") }
# New each time: nothing in the folder of a pass is emptied nor used again.
function New-Own([string]$name) {
  $folder = "$Out\$name-$((++$script:made))"
  New-Item -ItemType Directory $folder | Out-Null
  $script:owned += $folder
  $folder
}
function Use-EmptyStores { $env:PLAYPRINT_TEST_STORES = $script:stores = New-Own 'sans-boutique' }
function Use-InventedData([switch]$StoresOnly) {
  $folder = New-Own 'invente'
  [Guard]::Check()
  & "$tools\invented.exe" $folder | Out-Null
  if ($LASTEXITCODE) { throw 'No invented data' }
  if (-not $StoresOnly) { Copy-Item "$folder\playprint.db" "$data\playprint.db" }
  $env:PLAYPRINT_TEST_STORES = $script:stores = "$folder\magasins"
}
function Start-Game {
  $script:gameProcess = Start-Own $game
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
  if (-not (Clear-Made $testPlaces $Out)) { throw 'The places of this pass are still used.' }
}
# Another installation, with nothing of the one before.
function Reset-Test {
  Clear-Test
  [Guard]::Check()
  $script:install = New-Own 'programme'
  $script:installed = "$install\playprint-test.exe"
  # The test setups refuse any other folder by themselves, whatever is typed in their
  # window: `REFUSE_OUTSIDE_PASS` in installer/hooks.nsh. The app hands it on.
  $env:PLAYPRINT_TEST_FOLDER = $install
  $env:WEBVIEW2_USER_DATA_FOLDER = New-Own 'webview'
  Use-EmptyStores
  foreach ($one in $testPlaces.Made) { Add-Place $Out $one }
}
function Get-Playing { if (Test-Path -LiteralPath "$tools\playing.exe") { "$(& "$tools\playing.exe")" } }
# Everything that is against a start. It only looks: `-Check` stops right after.
function Get-Obstacles {
  $setups = @()
  if ($guided) { $setups += $tryOld, $tryNew }
  if ('update' -in $blocks) { $setups += $Older, $Old, $New }
  $files = $setups + "$tools\playing.exe"
  if (-not $Pages) { $files += $game, "$tools\invented.exe" }
  if ($blocks | Where-Object { $_ -notin 'try', 'pages', 'update' }) { $files += $app }
  foreach ($file in $files) { if (-not (Test-Path -LiteralPath $file)) { "Il manque un fichier : $file" } }
  foreach ($setup in $setups) { if (Test-Path -LiteralPath $setup) { try { Assert-TestSetup $setup } catch { "Ce n'est pas une installation de test : $setup" } } }
  if ($guided) { Get-TryObstacles -Alone:$Pages }
  Get-WebviewRefusal (Get-WebviewPlaces)
  if (Get-Process playprint-test, playprint-test-window -ErrorAction SilentlyContinue) { 'La version de test est déjà ouverte.' }
  if (-not $Pages -and (Test-Port)) { "Le port $Port est déjà pris." }
  Get-Damaged $base | ForEach-Object { "Le journal de ce passage est abîmé ou illisible : $_" }
  $taken = @(Get-Taken $testPlaces)
  $taken | ForEach-Object { "Cette place est déjà prise, et reste telle quelle : $_" }
  if ($taken) { "Si un passage l'a faite, son fichier $markName dit lequel : lance npm run pass -- -Clean dans son dossier." }
  $idle = if ($guided) { $quietSeconds } else { ($desk.Now() - [Guard]::Since) / 1000 }
  Get-Refusals (Get-Playing) ([Win]::FullScreen()) $idle (Get-PlayerProcesses)
  if ([Guard]::Reason) { "Arrêté pendant ces vérifications : $([Guard]::Reason)" }
}

if ($Try) { 'Essai de la mise à jour, avec toi : trois choses, environ trois minutes. Ctrl+C arrête et range tout.' }
elseif ($Pages) { Get-PagesPlan }
else { "Passage : $($blocks -join ', '). Durée prévue : environ $([Math]::Ceiling($seconds / 60)) minutes." }
$obstacles = @(Get-Obstacles)
if ($obstacles) { 'Ne démarre pas.'; $obstacles | ForEach-Object { "- $_" }; Exit-Pass 2 }
if ($onlyCheck) { "Rien ne s'y oppose. Rien n'a été ouvert ni écrit."; Exit-Pass 0 }

[Own]::Begin()
$total = [Diagnostics.Stopwatch]::StartNew()
$stopped = $player = $null
$made = 0
$owned = @()
$tryFailed = ''
$tryDone = $false
$console = if ($guided) { [Console]::TreatControlCAsInput }
try {
  try {
    # Ctrl+C is a key from here on: a stop tidies up like the end.
    if ($guided) { [Console]::TreatControlCAsInput = $true; $desk.Open(); [Guard]::Start($desk, 1200) }
    $Out = New-Pass $base
    $report = "$Out\rapport.txt"
    [Own]::Places = @("$Out\") + @($app, $game, $Older, $Old, $New, $tryOld, $tryNew | ForEach-Object { [IO.Path]::GetFullPath($_) })
    $player = Get-PlayerState (Get-PlayerPlaces) (Get-PlayerProcesses)
    Write-Line "Le Playprint installé, avant : $(Write-PlayerState $player)"
    Clear-TestEnvironment
    # What the setups, the app and Windows' own tools put aside goes there.
    $env:TEMP = $env:TMP = New-Own 'temporaire'
    foreach ($current in $blocks) {
      Write-Line "`r`n--- $($folders[$current])"
      $clock = [Diagnostics.Stopwatch]::StartNew()
      New-Item -ItemType Directory "$Out\$($folders[$current])" | Out-Null
      try { Reset-Test; & "Test-$current" }
      catch {
        if ($guided -or [Guard]::Reason) { throw }
        Check "La partie « $($folders[$current]) » va à son terme" $false "$_"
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
    Close-Own
    if ([Guard]::Reason) { $stopped = [Guard]::Reason }
    [Guard]::Stop()
    if ($guided) { $desk.Close() }
    if ($Out) {
      $settled = Clear-Made $testPlaces $Out
      $extra = if ($Pages) { @(Clear-Pages) }
      $left = @(Get-Taken $testPlaces)
      Write-Line "`r`n--- fin"
      if ($settled) { Write-Line 'Enlevé : les données inventées de Playprint Test, et ses deux traces dans Windows.' }
      Check 'Rien ne reste hors du dossier de ce passage' (-not $left) ($left -join ', ')
      if ($Pages) { Check 'De ces pages, il ne reste que les images et ce rapport' (-not $extra) ($extra -join ', ') }
      if ($player) {
        $after = Get-PlayerState (Get-PlayerPlaces) (Get-PlayerProcesses)
        Write-Line "      Le Playprint installé, après : $(Write-PlayerState $after)"
        $changed = Compare-PlayerState $player $after
        Check "Le Playprint installé n'a pas bougé" (-not $changed) ($changed -join ', ')
        # Opened by the player meanwhile, it changes by itself: that is not the update.
        if ($changed -and $tryDone -and -not $stopped -and -not $after.running.Count) { $tryFailed = "Ton Playprint installé a changé : $($changed -join ', ')" }
      }
      if (-not $settled) { Write-Line 'Un fichier était encore ouvert. Pour enlever ce qui reste : npm run pass -- -Clean' }
    }
  }
  if (-not $Out) { "Rien n'a été ouvert : $stopped" }
  else {
    if ($Try) { Write-Line "`r`nMISE À JOUR : $(Get-Verdict $tryFailed $tryDone $stopped)" }
    elseif ($Pages) { Write-Line "`r`nPAGES : $(Get-Verdict $tryFailed $tryDone $stopped 'des pages')" }
    elseif ($stopped) { Write-Line "ARRÊTÉ avant la fin, le passage ne dit rien du reste : $stopped" }
    Write-Line ("{0} échec(s){1}, {2:n0} s. Rapport : $report" -f $failures, $(if ($guided) { ' dans le rangement' } elseif ($stopped) { " avant l'arrêt" }), $total.Elapsed.TotalSeconds)
    Write-Line 'Tout le reste est dans ce dossier. Une fois regardé, npm run pass -- -Clean l''enlève.'
  }
} finally { if ($guided) { [Console]::TreatControlCAsInput = $console } }
Exit-Pass $(if ($tryFailed) { 1 } elseif ($stopped -and -not $tryDone) { 3 } elseif ($failures) { 1 } else { 0 })
