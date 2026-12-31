# What the pass may touch, what it must not, and when it must not start.
# Nothing runs when this file is read.
. "$PSScriptRoot\mark.ps1"

# The folders everything below starts from, as Windows knows them. The app and the
# scripts read the environment: another answer there is a reason to stop.
function Get-Roots {
  $roots = @{ Registry = 'HKCU:\Software' }
  foreach ($one in @('Local', 'LocalApplicationData', $env:LOCALAPPDATA), @('Roaming', 'ApplicationData', $env:APPDATA)) {
    $known = [Environment]::GetFolderPath($one[1])
    if ($one[2] -ne $known) { throw "The environment and Windows disagree about $($one[1]): '$($one[2])', '$known'" }
    $roots[$one[0]] = $known
  }
  foreach ($one in 'Programs', 'Desktop') { $roots[$one] = [Environment]::GetFolderPath($one) }
  $roots
}
# A drive, then at least one folder, written in full.
function Assert-Root([string]$path) {
  if ($path -notmatch '^[A-Za-z]:\\[^\\/]' -or $path -match '[/*?"<>|]' -or [IO.Path]::GetFullPath($path) -ne $path -or $path.EndsWith('\')) { throw "Not a full path: '$path'" }
}
# Every place of the test identity, and no other.
function Get-TestPlaces($roots = (Get-Roots)) {
  foreach ($one in 'Local', 'Roaming', 'Programs', 'Desktop') { Assert-Root $roots[$one] }
  if ($roots.Registry -cnotmatch '^HKCU:\\Software(\\[^\\*?]+)*$') { throw "Not a place of this account: '$($roots.Registry)'" }
  $run = "$($roots.Registry)\Microsoft\Windows\CurrentVersion"
  @{
    Roots = $roots
    Folders = @("$($roots.Local)\Playprint Test", "$($roots.Local)\fr.playprint.desktop.test", "$($roots.Roaming)\fr.playprint.desktop.test")
    Keys = @("$run\Uninstall\Playprint Test", "$($roots.Registry)\Playprint Test")
    Lists = @("$run\Run", "$run\Explorer\StartupApproved\Run")
    # Where a setup would write its shortcuts. The pass always starts it with /NS:
    # it makes none, so one of that name is never ours. Neither is a startup line.
    Links = @("$($roots.Programs)\Playprint Test.lnk", "$($roots.Desktop)\Playprint Test.lnk")
    Target = "$($roots.Local)\Playprint Test\playprint-test.exe"
    # Followed by the number of a pass: see mark.ps1.
    Journal = "$($roots.Local)\Playprint Test.passage"
  }
}
function Test-Entry([string]$list, [string]$value) {
  $key = Get-Item -LiteralPath $list -ErrorAction SilentlyContinue
  [bool]($key -and $key.GetValueNames() -contains $value)
}
# Whatever is there under the names of the test version and of the pass, as text,
# made by a pass or not. `$work` is the folder of the temporary files.
function Get-Left($places, [string[]]$work) {
  $folders = @($places.Folders) + @($work | Where-Object { $_ })
  @($folders + $places.Links | Where-Object { Test-There $_ })
  foreach ($one in $folders + $places.Journal) {
    $parent = Split-Path $one
    if (Test-There $parent) { [IO.Directory]::GetFileSystemEntries($parent, "$(Split-Path $one -Leaf).*") | Where-Object { ($_ -creplace $numbered) -eq $one -and $_ -cmatch $numbered } }
  }
  foreach ($one in $places.Keys) {
    if (Test-Path -LiteralPath $one) { $one }
    $parent = Open-Key (Split-Path $one) $false
    if ($parent) {
      try { $parent.GetSubKeyNames() | Where-Object { ($_ -creplace $numbered) -eq (Split-Path $one -Leaf) -and $_ -cmatch $numbered } | ForEach-Object { "$(Split-Path $one)\$_" } } finally { $parent.Close() }
    }
  }
  $places.Lists | Where-Object { Test-Entry $_ 'Playprint Test' } | ForEach-Object { "$_ > Playprint Test" }
}
# With what a folder still holds, a few files at most: links are not followed.
function Write-Left([string[]]$left) {
  foreach ($one in $left) {
    $files = @(if (-not (Test-Key $one) -and [IO.Directory]::Exists($one)) { Get-Inside $one | Select-Object -First 5 })
    if ($files) { "$one ($(($files | ForEach-Object { $_.Substring($one.Length + 1) }) -join ' ; '))" } else { $one }
  }
}
function Get-Inside([string]$folder) {
  if ([IO.File]::GetAttributes($folder) -band [IO.FileAttributes]::ReparsePoint) { return }
  try { $all = [IO.Directory]::GetFileSystemEntries($folder) } catch { return }
  foreach ($one in $all) { if ([IO.Directory]::Exists($one)) { Get-Inside $one } else { $one } }
}
# Each place must be, letter for letter, the one worked out again from its roots.
# Otherwise nothing at all is deleted.
function Assert-TestPlaces($places) {
  $expected = Get-TestPlaces $places.Roots
  foreach ($kind in 'Folders', 'Keys', 'Lists', 'Links', 'Target', 'Journal') {
    if (($places[$kind] -join '|') -cne ($expected[$kind] -join '|')) { throw "Not the places of the test identity: $($places[$kind] -join ', ')" }
  }
}
# The places of the test version, empty, for one installation.
function Add-TestPlaces($pass, $player) {
  $why = Get-SpotRefusal $pass.Places $player
  if ($why) { throw $why }
  foreach ($one in @($pass.Places.Folders) + @($pass.Places.Keys)) { Add-Place $pass $one }
}
# What is left at the end, in two sentences: what a pass made and could not remove,
# and what nothing proves to be ours, which stays as it is. Nothing when all is gone.
function Get-Leftovers($places, $passes, [string[]]$work) {
  $left = @(Get-Left $places $work)
  $mine = @($passes | Where-Object { $_ } | ForEach-Object { Get-Mine $_; if (Test-There $_.Journal) { $_.Journal } })
  $ours = @($left | Where-Object { $_ -in $mine })
  $others = @($left | Where-Object { $_ -notin $mine })
  if ($ours) { "Fait par un passage et pas encore enlevé : $((Write-Left $ours) -join ', ')" }
  if ($others) { "Laissé tel quel, car rien ne prouve qu'un passage l'a fait : $((Write-Left $others) -join ', ')" }
}
# `-Clean`: whatever the passes that did not end have left, at any step.
function Invoke-Clean($places, [string]$work, [int]$tries = 20) {
  $passes = @(Get-Passes $places)
  $where = @(@($work) + @($passes | ForEach-Object Work) | Where-Object { $_ } | Sort-Object -Unique)
  $found = @(Get-Left $places $where)
  foreach ($one in $passes) { Close-Pass $one $tries }
  $now = @(Get-Left $places $where)
  $gone = @($found | Where-Object { $_ -notin $now })
  if ($gone) { "Nettoyé : $($gone -join ', ')" }
  Get-Leftovers $places $passes $where
  if (@($passes | ForEach-Object { Get-Mine $_ }) -and (Get-Process playprint-test -ErrorAction SilentlyContinue)) { 'La version de test est ouverte. Ferme-la, puis relance ce nettoyage.' }
  if (-not $found) { 'Rien ne reste de la version de test.' }
}

# Why nothing may be installed in the folder of the test version, or nothing.
# Asked before the pass starts, then again right before the first write.
function Get-SpotRefusal($places, $player) {
  try { Assert-TestPlaces $places } catch { return "$_" }
  $taken = @(@($places.Folders) + @($places.Links) | Where-Object { Test-There $_ }) + @($places.Keys | Where-Object { Test-Path -LiteralPath $_ }) + @($places.Lists | Where-Object { Test-Entry $_ 'Playprint Test' })
  if ($taken) { return "La place de la version de test est déjà prise, et reste telle quelle : $($taken -join ', ')" }
  # Through a link, the setup would write somewhere else.
  foreach ($one in $places.Folders) {
    $link = Get-LinkAbove $one
    if ($link) { return "Ce dossier mène ailleurs : $link" }
  }
  $folder = $places.Folders[0]
  # Where the player's own Playprint is, and where Windows says that it is.
  $own = @(Split-Path $player.App)
  $said = "$((Get-ItemProperty -LiteralPath $player.Entry -ErrorAction SilentlyContinue).UninstallString)".Trim('"')
  if ($said) { $own += Split-Path $said }
  foreach ($one in $own) {
    if ("$one\".StartsWith("$folder\", 'OrdinalIgnoreCase') -or "$folder\".StartsWith("$one\", 'OrdinalIgnoreCase')) { return "Le Playprint installé est à cet endroit : $one" }
  }
}
# After the old version is there, before the new one: a setup follows this entry.
function Test-Spot($places) {
  $said = "$((Get-ItemProperty -LiteralPath $places.Keys[0] -ErrorAction SilentlyContinue).UninstallString)"
  $said -ceq "`"$($places.Folders[0])\uninstall.exe`"" -and (Test-There $places.Target)
}
# What the pass was given by the terminal it runs in, and must not follow: other
# stores, downloads, another WebView, a proxy between the app and this PC.
function Clear-TestEnvironment {
  Get-ChildItem Env: | Where-Object { $_.Name -match '^(PLAYPRINT_|WEBVIEW2_)|^(HTTP|HTTPS|ALL|NO)_PROXY$|^(NODE_OPTIONS|NODE_USE_ENV_PROXY|REQUEST_METHOD)$' } |
    ForEach-Object { [Environment]::SetEnvironmentVariable($_.Name, $null) }
  # The client of the app asks Windows for its proxy too, except for these.
  $env:NO_PROXY = '127.0.0.1,localhost'
}
# The page of the test version only shows what it holds. WebView would ask Microsoft
# about itself: it is sent to a proxy that does not exist. No value holds a space.
function Get-WebviewArguments([int]$port) {
  "--remote-debugging-port=$port --disable-background-networking --disable-component-update --proxy-server=http://127.0.0.1:9 --proxy-bypass-list=localhost;*.localhost;127.0.0.1"
}
# Where Tauri's setup looks for WebView, in the same order. Without it, a setup of
# 0.1.0 or 0.2.0 would download it and install it for the whole PC.
function Get-WebviewPlaces {
  $id = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
  "HKLM:\SOFTWARE\WOW6432Node\$id", "HKCU:\SOFTWARE\$id"
}
function Get-WebviewRefusal([string[]]$places) {
  foreach ($one in $places) {
    $version = "$((Get-ItemProperty -LiteralPath $one -ErrorAction SilentlyContinue).pv)"
    if ($version -and $version -ne '0.0.0.0') { return }
  }
  'WebView2 manque sur ce PC : une installation irait le chercher sur Internet.'
}
# What `npm run update:build` puts together, and seals in `essai.json`.
$tryFiles = 'Playprint Test_9.0.0_x64-setup.exe', 'Playprint Test_9.1.0_x64-setup.exe', 'Playprint Test_9.1.0_x64-setup.exe.sig', 'Playprint Test_9.1.0_early.exe', 'Playprint Test_9.1.0_early.exe.sig', '9.0.0.nsi', '9.1.0.nsi'
# These setups come from the sources that are here, not one byte has changed since,
# and their generated scripts are kept beside and do not install WebView.
function Get-SourceRefusal([string]$folder, [string]$now) {
  $again = 'Refais-les : npm run update:build'
  try { $made = [IO.File]::ReadAllText("$folder\essai.json") | ConvertFrom-Json } catch { return "Les installations d'essai manquent, ou leur liste est illisible. $again" }
  if ("$($made.commit)" -cne $now -or $now -notmatch '^[0-9a-f]{40}$') { return "Les installations d'essai ne viennent pas exactement de ce commit. $again" }
  foreach ($name in $tryFiles) {
    $said = "$($made.files.$name)"
    if (-not (Test-Path -LiteralPath "$folder\$name")) { return "Il manque un fichier de l'essai : $name. $again" }
    if (-not $said -or (Get-FileHash -LiteralPath "$folder\$name" -Algorithm SHA256).Hash -ne $said) { return "Un fichier de l'essai a changé depuis sa construction : $name. $again" }
    if ($name -like '*.nsi' -and [IO.File]::ReadAllText("$folder\$name") -notmatch '(?m)^!define INSTALLWEBVIEW2MODE ""\r?$') { return "Une installation d'essai pourrait télécharger WebView2 : $name. $again" }
  }
}
# As an administrator, the setup would open the app through Windows' own shell: it
# would lose its invented stores, and the pass could not close it.
function Test-Administrator {
  $me = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
  $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}
# From the click until another Playprint is there and the old one is gone. `$look`
# says what runs now: the numbers of the Playprints, and whether the setup is seen.
function Watch-Replacement([int]$old, [scriptblock]$look, [int]$seconds = 60) {
  $seen = [pscustomobject]@{ Most = 0; Setup = $false; Closed = $false; Next = 0; Seconds = 0.0 }
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $seconds) {
    $now = & $look
    $apps = @($now.Apps)
    $seen.Most = [Math]::Max($seen.Most, $apps.Count)
    if ($now.Setup) { $seen.Setup = $true }
    # A moment without any: the old one really closed first.
    if (-not $apps.Count) { $seen.Closed = $true }
    $next = @($apps | Where-Object { $_ -ne $old })
    if ($next.Count -and $old -notin $apps) { $seen.Next = $next[0]; break }
    [Guard]::Rest(50)
  }
  $seen.Seconds = $clock.Elapsed.TotalSeconds
  $seen
}

# One pass or one cleaning at a time on this PC, wherever it is started from.
# Windows makes this name only if nobody has it, and frees it with the process.
# Nothing is returned when somebody else has it.
function Enter-Pass([string]$name = 'Global\playprint-pass') {
  $made = $false
  try { $lock = New-Object Threading.Mutex $true, $name, ([ref]$made) } catch [UnauthorizedAccessException] { return }
  if ($made) { return $lock }
  $lock.Dispose()
}

# The player's own Playprint, from outside: dates and presence, never content.
function Get-PlayerPlaces {
  $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'
  @{
    App = "$env:LOCALAPPDATA\Playprint\playprint.exe"
    Entry = "$run\Uninstall\Playprint"
    Memory = 'HKCU:\Software\Playprint'
    Lists = @("$run\Run", "$run\Explorer\StartupApproved\Run")
    Links = @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))
    Data = "$env:LOCALAPPDATA\fr.playprint.desktop\playprint.db"
  }
}
function Get-PlayerState($places, [int[]]$running) {
  $about = { param($path) $file = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue; if ($file) { "$($file.Length) $($file.LastWriteTimeUtc.Ticks)" } else { 'absent' } }
  $data = Get-Item -LiteralPath $places.Data -ErrorAction SilentlyContinue
  [ordered]@{
    'version' = "$((Get-ItemProperty -LiteralPath $places.Entry -ErrorAction SilentlyContinue).DisplayVersion)"
    'program' = & $about $places.App
    'startup entry' = ($places.Lists | ForEach-Object { Test-Entry $_ 'Playprint' }) -join ' '
    # Where its setup remembers its folder.
    'setup memory' = (Get-ChildItem -LiteralPath $places.Memory -ErrorAction SilentlyContinue | ForEach-Object { "$($_.PSChildName)=$($_.GetValue(''))" } | Sort-Object) -join ' '
    # `Playprint.lnk` only: `Playprint Test.lnk` is ours.
    'shortcuts' = ($places.Links | ForEach-Object { Get-ChildItem -LiteralPath $_ -Recurse -Filter 'Playprint.lnk' -ErrorAction SilentlyContinue } | ForEach-Object { "$($_.FullName) $($_.LastWriteTimeUtc.Ticks)" } | Sort-Object) -join ' '
    'data file' = if ($data) { "$($data.CreationTimeUtc.Ticks)" } else { 'absent' }
    # With the two files SQLite keeps beside it while it is open.
    'data written' = ('', '-wal', '-shm' | ForEach-Object { & $about "$($places.Data)$_" }) -join ' '
    'running' = @($running | Sort-Object)
  }
}
# What is not as it was. His own Playprint is closed when the pass starts, so
# nothing of it may change, and it must still be closed.
function Compare-PlayerState($before, $after) {
  foreach ($what in 'version', 'program', 'startup entry', 'setup memory', 'shortcuts', 'data file', 'data written') {
    if ($before[$what] -cne $after[$what]) { $what }
  }
  if ($before.running.Count -or $after.running.Count) { 'running' }
}
# For the report: nothing of the data, and no path.
function Write-PlayerState($state) {
  $size, $ticks = $state.program -split ' '
  $date = if ($ticks) { "du $((New-Object DateTime ([long]$ticks), 'Utc').ToLocalTime().ToString('yyyy-MM-dd HH:mm:ss')), $size octets" } else { $size }
  "version $(if ($state.version) { $state.version } else { 'absente' }), programme $date, démarrage avec Windows : $($state['startup entry']), raccourcis : $(if ($state.shortcuts) { 'oui' } else { 'non' }), données : $(if ($state['data file'] -eq 'absent') { 'absentes' } else { 'présentes' }), ouvert : $(if ($state.running.Count) { 'oui' } else { 'non' })"
}
function Get-PlayerProcesses { @(Get-Process playprint -ErrorAction SilentlyContinue | ForEach-Object Id) }

$quietSeconds = 120
# Every reason why the pass must not start, or nothing. `Playing` is the word of
# `examples/playing.rs`; anything unexpected is a reason.
function Get-Refusals([string]$Playing, [bool]$FullScreen, [double]$IdleSeconds, [int[]]$Installed) {
  # First, since only the player can do something about it. Never closed from here.
  if ($Installed) { "Ton Playprint est ouvert. Quitte-le d'abord : clic droit sur son icône près de l'horloge, puis « Quitter ». Le passage ne le ferme jamais lui-même." }
  if ($FullScreen) { 'Un programme est en plein écran.' }
  switch -CaseSensitive ($Playing) {
    'nobody' { }
    'game' { 'Un jeu est ouvert.' }
    'launcher' { 'Un lanceur de jeux est au premier plan.' }
    'unknown' { "Windows refuse de dire quel programme est ouvert : c'est peut-être un jeu." }
    default { "Impossible de savoir si quelqu'un joue." }
  }
  if ($IdleSeconds -lt $quietSeconds) { "La souris ou le clavier a servi il y a $([int][Math]::Floor($IdleSeconds)) s. Il faut $quietSeconds s sans rien toucher." }
}
