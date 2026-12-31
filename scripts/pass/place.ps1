# What the pass may touch, what it must not, and when it must not start.
# Nothing runs when this file is read.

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
    # The two files the setup creates, and what they start.
    Links = @("$($roots.Programs)\Playprint Test.lnk", "$($roots.Desktop)\Playprint Test.lnk")
    Target = "$($roots.Local)\Playprint Test\playprint-test.exe"
  }
}
# True for a link too, even one that leads nowhere.
function Test-There([string]$path) {
  try { [void][IO.File]::GetAttributes($path); $true } catch { $false }
}
# Deletes a file or a folder with what it holds. A junction or a symbolic link, at
# the top or inside, is removed itself: what it points to is never opened.
# What cannot be deleted stays, and the caller looks at what is left.
function Remove-Tree([string]$path) {
  Assert-Root $path
  # This form has no limit of length: a page's cache goes deep.
  Remove-Entry "\\?\$path"
}
function Remove-Entry([string]$path) {
  try {
    $about = [IO.File]::GetAttributes($path)
    if (-not ($about -band [IO.FileAttributes]::Directory)) {
      if ($about -band [IO.FileAttributes]::ReadOnly) { [IO.File]::SetAttributes($path, 'Normal') }
      [IO.File]::Delete($path)
      return
    }
    if (-not ($about -band [IO.FileAttributes]::ReparsePoint)) {
      foreach ($one in [IO.Directory]::GetFileSystemEntries($path)) { Remove-Entry $one }
    }
    # Never recursive: a folder that still holds something refuses.
    [IO.Directory]::Delete($path, $false)
  } catch { }
}
function Test-Entry([string]$list, [string]$value) {
  $key = Get-Item -LiteralPath $list -ErrorAction SilentlyContinue
  [bool]($key -and $key.GetValueNames() -contains $value)
}
# What a shortcut starts, or nothing if Windows cannot read it.
function Get-LinkTarget([string]$link) {
  try { (New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath } catch { }
}
# What is there of the test identity, as text. A shortcut of that name counts
# whatever it starts: the setup would write over it.
function Get-Left($places) {
  @($places.Folders + $places.Links | Where-Object { Test-There $_ }) +
  @($places.Keys | Where-Object { Test-Path -LiteralPath $_ }) +
  @($places.Lists | Where-Object { Test-Entry $_ 'Playprint Test' } | ForEach-Object { "$_ > Playprint Test" })
}
# Each place must be, letter for letter, the one worked out again from its roots.
# Otherwise nothing at all is deleted.
function Assert-TestPlaces($places) {
  $expected = Get-TestPlaces $places.Roots
  foreach ($kind in 'Folders', 'Keys', 'Lists', 'Links', 'Target') {
    if (($places[$kind] -join '|') -cne ($expected[$kind] -join '|')) { throw "Not the places of the test identity: $($places[$kind] -join ', ')" }
  }
}
# Works after a stop: it asks nothing of the guard.
function Clear-Places($places, [int]$tries = 20) {
  Assert-TestPlaces $places
  for ($try = 0; $try -lt $tries -and (Get-Left $places); $try++) {
    if ($try) { Start-Sleep -Milliseconds 250 }
    foreach ($one in $places.Folders) { if (Test-There $one) { Remove-Tree $one } }
    foreach ($one in $places.Keys) {
      if (Test-Path -LiteralPath $one) { Remove-Item -LiteralPath $one -Recurse -Force -ErrorAction SilentlyContinue }
    }
    foreach ($list in $places.Lists) {
      if (Test-Entry $list 'Playprint Test') { Remove-ItemProperty -LiteralPath $list -Name 'Playprint Test' -ErrorAction SilentlyContinue }
    }
    foreach ($link in $places.Links) {
      # One that starts something else is not ours: it stays, and is reported. An
      # empty one starts nothing: a setup was killed while it wrote it.
      if ((Test-There $link) -and ((Get-LinkTarget $link) -eq $places.Target -or (Get-Item -LiteralPath $link).Length -eq 0)) { Remove-Tree $link }
    }
  }
}
# What the pass makes in its own report folder, besides the report and captures.
# The setup started by the app itself leaves its files in the last one.
function Clear-Work([string]$out) {
  foreach ($one in 'invente', 'sans-boutique', 'temporaire') { if (Test-There "$out\$one") { Remove-Tree "$out\$one" } }
}
# `-Clean`: whatever a killed pass left, at any step. These names belong to the
# test version only, so nothing else has to say that it was ours.
function Invoke-Clean($places, [string]$out, [int]$tries = 20) {
  $found = @(Get-Left $places)
  Clear-Places $places $tries
  Clear-Work $out
  $left = @(Get-Left $places)
  if ($left) {
    "Il reste : $($left -join ', ')"
    if (Get-Process playprint-test -ErrorAction SilentlyContinue) { 'La version de test est ouverte. Ferme-la, puis relance ce nettoyage.' }
    elseif ($left | Where-Object { $_ -in $places.Links }) { "Un raccourci de ce nom qui n'ouvre pas la version de test est laissé tel quel." }
  } elseif ($found) { "Nettoyé : $($found -join ', ')" }
  else { 'Rien ne reste de la version de test.' }
}

# Why nothing may be installed in the folder of the test version, or nothing.
# Asked before the pass starts, then again right before the first write.
function Get-SpotRefusal($places, $player) {
  try { Assert-TestPlaces $places } catch { return "$_" }
  $folder = $places.Folders[0]
  $taken = @($folder; $places.Links | Where-Object { $_ }) | Where-Object { Test-There $_ }
  $taken = @($taken) + @($places.Keys | Where-Object { Test-Path -LiteralPath $_ }) + @($places.Lists | Where-Object { Test-Entry $_ 'Playprint Test' })
  if ($taken) { return "La place de la version de test est déjà prise : $($taken -join ', ')" }
  # Through a link, the setup would write somewhere else.
  for ($up = Split-Path $folder; $up; $up = Split-Path $up) {
    if ([IO.File]::GetAttributes($up) -band [IO.FileAttributes]::ReparsePoint) { return "Ce dossier mène ailleurs : $up" }
  }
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
# Both setups come from the sources that are here, and from nothing else.
function Get-SourceRefusal([string]$made, [string]$now) {
  if ($made -cne $now -or $now -notmatch '^[0-9a-f]{40}$') { return "Les installations d'essai ne viennent pas exactement de ce commit. Refais-les : npm run update:build" }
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
# Why the pass must not start, or nothing. `Playing` is the word of
# `examples/playing.rs`; anything unexpected is a reason.
function Get-Refusal([string]$Playing, [bool]$FullScreen, [double]$IdleSeconds, [int[]]$Installed) {
  # First, since only the player can do something about it. Never closed from here.
  if ($Installed) { return "Ton Playprint est ouvert. Quitte-le d'abord : clic droit sur son icône près de l'horloge, puis « Quitter ». Le passage ne le ferme jamais lui-même." }
  if ($FullScreen) { return 'Un programme est en plein écran.' }
  switch -CaseSensitive ($Playing) {
    'nobody' { }
    'game' { return 'Un jeu est ouvert.' }
    'launcher' { return 'Un lanceur de jeux est au premier plan.' }
    'unknown' { return "Windows refuse de dire quel programme est ouvert : c'est peut-être un jeu." }
    default { return "Impossible de savoir si quelqu'un joue." }
  }
  if ($IdleSeconds -lt $quietSeconds) { return "La souris ou le clavier a servi il y a $([int][Math]::Floor($IdleSeconds)) s. Il faut $quietSeconds s sans rien toucher." }
}
