# What the pass may touch, what it must not, and when it must not start.
# Nothing runs when this file is read.

# Every place of the test identity, and no other.
function Get-TestPlaces {
  $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'
  @{
    Folders = @("$env:LOCALAPPDATA\Playprint Test", "$env:LOCALAPPDATA\fr.playprint.desktop.test", "$env:APPDATA\fr.playprint.desktop.test")
    Keys = @("$run\Uninstall\Playprint Test", 'HKCU:\Software\Playprint Test')
    Lists = @("$run\Run", "$run\Explorer\StartupApproved\Run")
    # The two files the setup creates, and what they start.
    Links = @('Programs', 'Desktop' | ForEach-Object { "$([Environment]::GetFolderPath($_))\Playprint Test.lnk" })
    Target = "$env:LOCALAPPDATA\Playprint Test\playprint-test.exe"
  }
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
  @($places.Folders + $places.Keys | Where-Object { Test-Path -LiteralPath $_ }) +
  @($places.Lists | Where-Object { Test-Entry $_ 'Playprint Test' } | ForEach-Object { "$_ > Playprint Test" }) +
  @($places.Links | Where-Object { Test-Path -LiteralPath $_ })
}
# A wrong place is a mistake in this file: nothing is deleted then.
function Assert-TestPlaces($places) {
  foreach ($place in $places.Folders + $places.Keys) {
    if ((Split-Path $place -Leaf) -cnotin 'Playprint Test', 'fr.playprint.desktop.test') { throw "Not a place of the test identity: $place" }
  }
  foreach ($link in $places.Links) {
    if ((Split-Path $link -Leaf) -cne 'Playprint Test.lnk') { throw "Not a shortcut of the test identity: $link" }
  }
  if ($places.Target -cnotlike '*\Playprint Test\playprint-test.exe') { throw "Not the test program: $($places.Target)" }
}
# Works after a stop: it asks nothing of the guard.
function Clear-Places($places) {
  Assert-TestPlaces $places
  for ($try = 0; $try -lt 20 -and (Get-Left $places); $try++) {
    if ($try) { Start-Sleep -Milliseconds 250 }
    foreach ($one in $places.Folders + $places.Keys) {
      if (Test-Path -LiteralPath $one) { Remove-Item -LiteralPath $one -Recurse -Force -ErrorAction SilentlyContinue }
    }
    foreach ($list in $places.Lists) {
      if (Test-Entry $list 'Playprint Test') { Remove-ItemProperty -LiteralPath $list -Name 'Playprint Test' -ErrorAction SilentlyContinue }
    }
    foreach ($link in $places.Links) {
      # One that starts something else is not ours: it stays, and is reported.
      if ((Test-Path -LiteralPath $link) -and (Get-LinkTarget $link) -eq $places.Target) { Remove-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue }
    }
  }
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
