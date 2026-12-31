# What the pass may touch, what it must not, and when it must not start.
# Nothing runs when this file is read.
#
# A pass works in a folder of its own, new and with a random name, in
# `.validation/pass`. Three places must be elsewhere, because Windows or the app says
# where: the data of the test version and two registry keys. They are made only if
# their name is free. Each holds a mark: which pass made it, and which place it is.
# The mark of the folder of the pass is its journal: it goes last, once the three
# others are settled. In doubt a place is kept and named, never deleted.
#
# This is for accidents: a crash, a kill, something left or already there. Not for a
# program that would replace our folders between two lines.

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
    # What a pass makes, and removes.
    Made = @("$($roots.Local)\fr.playprint.desktop.test", "$run\Uninstall\Playprint Test", "$($roots.Registry)\Playprint Test")
    Folders = @("$($roots.Local)\Playprint Test", "$($roots.Local)\fr.playprint.desktop.test", "$($roots.Roaming)\fr.playprint.desktop.test")
    Keys = @("$run\Uninstall\Playprint Test", "$($roots.Registry)\Playprint Test")
    # Never written: a setup is started with /NS, and no block turns the startup on.
    Lists = @("$run\Run", "$run\Explorer\StartupApproved\Run")
    Links = @("$($roots.Programs)\Playprint Test.lnk", "$($roots.Desktop)\Playprint Test.lnk")
  }
}
function Test-Entry([string]$list, [string]$value) {
  $key = Get-Item -LiteralPath $list -ErrorAction SilentlyContinue
  [bool]($key -and $key.GetValueNames() -contains $value)
}
# True for a link too, even one that leads nowhere.
function Test-There([string]$path) { [IO.File]::Exists($path) -or [IO.Directory]::Exists($path) }
function Test-Key([string]$path) { $path.StartsWith('HKCU:\') }
# Whatever has a name of the test version, as text.
function Get-Taken($places) {
  @(@($places.Folders) + @($places.Links) | Where-Object { Test-There $_ }) +
  @($places.Keys | Where-Object { Test-Path -LiteralPath $_ }) +
  @($places.Lists | Where-Object { Test-Entry $_ 'Playprint Test' } | ForEach-Object { "$_ > Playprint Test" })
}

$markName = 'passage-de-test.txt'
$passName = '^[0-9]{8}-[0-9]{6}-[0-9a-f]{8}\z'
function Get-MarkText([string]$pass, [string]$place) { "playprint-pass`r`n$pass`r`n$place`r`n" }
# absent, ours, other, or unreadable, which is not absent. A link is never ours.
function Get-State([string]$pass, [string]$place) {
  try {
    if (Test-Key $place) {
      $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($place.Substring(6))
      if (-not $key) { return 'absent' }
      try { $said = $key.GetValue($markName) } finally { $key.Close() }
    } else {
      if ([IO.File]::GetAttributes($place) -band [IO.FileAttributes]::ReparsePoint) { return 'other' }
      $said = [IO.File]::ReadAllText("$place\$markName")
    }
  } catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] {
    return $(if (Test-There $place) { 'other' } else { 'absent' })
  } catch { return 'unreadable' }
  if ([string]::Equals("$said", (Get-MarkText $pass $place), [StringComparison]::Ordinal)) { 'ours' } else { 'other' }
}
# Makes a place that is not there, with its mark first.
function Add-Place([string]$pass, [string]$place) {
  # Refused by Windows when the name is taken, whatever has it.
  New-Item $place -ErrorAction Stop -ItemType $(if (Test-Key $place) { 'Key' } else { 'Directory' }) | Out-Null
  $text = Get-MarkText $pass $place
  if (Test-Key $place) { New-ItemProperty -LiteralPath $place $markName -Value $text | Out-Null } else { [IO.File]::WriteAllText("$place\$markName", $text) }
}
function New-Pass([string]$base) {
  [void][IO.Directory]::CreateDirectory($base)
  $pass = "$base\$((Get-Date).ToString('yyyyMMdd-HHmmss'))-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
  Add-Place $pass $pass
  $pass
}

# A folder and what it holds. Links go without being entered, and what Windows
# refuses stays: no attribute is changed, a file may have another name elsewhere.
function Remove-Tree([string]$path) {
  Assert-Root $path
  # This form has no limit of length: a page's cache goes deep.
  Remove-Inside "\\?\$path"
}
function Remove-Inside([string]$folder) {
  try {
    if (-not ([IO.File]::GetAttributes($folder) -band [IO.FileAttributes]::ReparsePoint)) {
      foreach ($one in [IO.Directory]::GetDirectories($folder)) { Remove-Inside $one }
      foreach ($one in [IO.Directory]::GetFiles($folder)) { try { [IO.File]::Delete($one) } catch { } }
    }
    [IO.Directory]::Delete($folder)
  } catch { }
}
# Only what this pass made. Its mark goes last, once it is read again.
function Remove-Place([string]$pass, [string]$place) {
  if ((Get-State $pass $place) -ne 'ours') { return }
  try {
    if (Test-Key $place) { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($place.Substring(6)); return }
    foreach ($one in [IO.Directory]::GetFileSystemEntries($place)) {
      if ([IO.Directory]::Exists($one)) { Remove-Tree $one } elseif ($one -ne "$place\$markName") { try { [IO.File]::Delete($one) } catch { } }
    }
    if ([IO.Directory]::GetFileSystemEntries($place).Count -eq 1 -and (Get-State $pass $place) -eq 'ours') {
      [IO.File]::Delete("$place\$markName"); [IO.Directory]::Delete($place)
    }
  } catch { }
}
# The three places outside of the folder of the pass. Works after a stop: it asks
# nothing of the guard. True once none of them can still be ours.
function Clear-Made($places, [string]$pass, [int]$tries = 20) {
  for ($try = 0; $try -lt $tries; $try++) {
    if ($try) { Start-Sleep -Milliseconds 250 }
    foreach ($one in $places.Made) { Remove-Place $pass $one }
    if (-not ($places.Made | Where-Object { (Get-State $pass $_) -in 'ours', 'unreadable' })) { return $true }
  }
  $false
}
function Get-PassFolders([string]$base) { if (Test-There $base) { [IO.Directory]::GetFileSystemEntries($base) } }
# A folder of a pass whose journal says something else, or nothing.
function Get-Damaged([string]$base) {
  Get-PassFolders $base | Where-Object { (Split-Path $_ -Leaf) -cmatch $passName -and (Get-State $_ $_) -ne 'ours' }
}
# `-Clean`: every pass of this workspace, ended or killed, captures included.
function Invoke-Clean($places, [string]$base, [int]$tries = 20) {
  foreach ($pass in Get-PassFolders $base) {
    if ((Split-Path $pass -Leaf) -cnotmatch $passName -or (Get-State $pass $pass) -ne 'ours') { "Laissé tel quel, rien ne prouve que c'est un passage : $pass"; continue }
    # Its journal stays as long as something outside may need it.
    if (Clear-Made $places $pass $tries) { Remove-Place $pass $pass }
    if (Test-There $pass) { "Pas encore enlevé, un fichier est ouvert, protégé ou illisible. Relance ce nettoyage : $pass" } else { "Enlevé : $pass" }
  }
  foreach ($one in Get-Taken $places) { "Laissé tel quel, aucun passage d'ici ne l'a fait : $one" }
}

# The player's own terminal may have given these to the pass, which must not follow
# them: other stores, downloads, another WebView, a proxy between the app and this PC.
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
