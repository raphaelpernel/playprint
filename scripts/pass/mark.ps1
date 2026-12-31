# What says that a place was made by this pass. Nothing is deleted without it.
# Nothing runs when this file is read.
#
# A pass has a number drawn at random. The first thing it writes is its journal, an
# empty file whose name already holds that number, then what it needs to be tidied
# up. A place is made beside its own name, `<place>.<number>`, with its mark in it,
# then takes its name in one step, which Windows refuses if somebody has it. It goes
# the other way round: renamed first, its mark deleted last. So whenever a pass is
# killed, what it leaves holds its number, and nothing else does.

$markName = 'passage-de-test.txt'
$numbered = '\.[0-9a-f]{32}$'
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Keys {
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode)] public static extern int RegRenameKey(IntPtr parent, string from, string to);
}
"@

# True for a link too, even one that leads nowhere.
function Test-There([string]$path) {
  [IO.File]::Exists($path) -or [IO.Directory]::Exists($path)
}
# The first link met from this place up to the drive, or nothing.
function Get-LinkAbove([string]$path) {
  for ($up = $path; $up; $up = [IO.Path]::GetDirectoryName($up)) {
    # Not there yet: what is above is still looked at.
    if ((Test-There $up) -and ([IO.File]::GetAttributes($up) -band [IO.FileAttributes]::ReparsePoint)) { return $up }
  }
}
function Test-Key([string]$path) { $path.StartsWith('HKCU:\') }
function Test-Exists([string]$path) { if (Test-Key $path) { Test-Path -LiteralPath $path } else { Test-There $path } }
function Open-Key([string]$path, [bool]$write) { [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($path.Substring(6), $write) }

function Get-MarkText([string]$number, [string]$path) { "playprint-pass`r`n$number`r`n$path`r`n" }
# The mark of a place, or nothing. Never read through a link.
function Read-Mark([string]$place) {
  try {
    if (Test-Key $place) {
      $key = Open-Key $place $false
      if (-not $key) { return }
      try { if ($key.GetValueNames() -contains $markName) { "$($key.GetValue($markName))" } } finally { $key.Close() }
    } else {
      $file = "$place\$markName"
      if (-not [IO.File]::Exists($file)) { return }
      $about = [IO.File]::GetAttributes($file)
      if ($about -band ([IO.FileAttributes]::ReparsePoint -bor [IO.FileAttributes]::Directory)) { return }
      if ((New-Object IO.FileInfo $file).Length -le 4096) { [IO.File]::ReadAllText($file) }
    }
  } catch { }
}
# This place, under its own name, was made by this pass.
function Test-Mine($pass, [string]$place) {
  (Test-Exists $place) -and ((Test-Key $place) -or -not (Get-LinkAbove $place)) -and
  (Read-Mark $place) -ceq (Get-MarkText $pass.Number $place)
}
# The same, on its way in or out. Its name holds the number: it is ours with its
# mark, or once nothing is left in it but a mark that was not written yet.
function Test-Passing($pass, [string]$place) {
  $beside = "$place.$($pass.Number)"
  if (-not (Test-Exists $beside)) { return $false }
  if (-not (Test-Key $place) -and (Get-LinkAbove $beside)) { return $false }
  if ((Read-Mark $beside) -ceq (Get-MarkText $pass.Number $place)) { return $true }
  try {
    if (Test-Key $place) {
      $key = Open-Key $beside $false
      try { return $key.ValueCount -eq 0 -and $key.SubKeyCount -eq 0 } finally { $key.Close() }
    }
    if (-not ([IO.File]::GetAttributes($beside) -band [IO.FileAttributes]::Directory)) { return $false }
    $inside = @([IO.Directory]::GetFileSystemEntries($beside))
    if (-not $inside) { return $true }
    $file = New-Object IO.FileInfo "$beside\$markName"
    $inside.Count -eq 1 -and $file.Exists -and $file.Length -eq 0 -and -not ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)
  } catch { $false }
}
# In one step, and never over something. Throws when the name is taken.
function Move-Place([string]$from, [string]$to) {
  if (-not (Test-Key $from)) { [IO.Directory]::Move($from, $to); return }
  $parent = Open-Key (Split-Path $from) $true
  try { $code = [Keys]::RegRenameKey($parent.Handle.DangerousGetHandle(), (Split-Path $from -Leaf), (Split-Path $to -Leaf)) } finally { $parent.Close() }
  if ($code) { throw "Windows did not rename this key ($code): $from" }
}
# Makes a place of this pass, or throws and leaves what is there as it is.
function Add-Place($pass, [string]$place) {
  $beside = "$place.$($pass.Number)"
  if (Test-Exists $place) { throw "This place is taken: $place" }
  if (Test-Exists $beside) { throw "This place is not tidied up: $beside" }
  $text = Get-MarkText $pass.Number $place
  if (Test-Key $place) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($beside.Substring(6))
    try { $key.SetValue($markName, $text) } finally { $key.Close() }
  } else {
    $link = Get-LinkAbove (Split-Path $place)
    if ($link) { throw "This folder leads elsewhere: $link" }
    [void][IO.Directory]::CreateDirectory($beside)
    [IO.File]::WriteAllText("$beside\$markName", $text)
  }
  try { Move-Place $beside $place } catch { Remove-Passing $pass $place; throw "This place was taken meanwhile: $place [$_]" }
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
      # The mark last, and only once the rest is gone.
      $mark = "$path\$markName"
      foreach ($one in [IO.Directory]::GetFileSystemEntries($path)) { if ($one -ne $mark) { Remove-Entry $one } }
      if ([IO.Directory]::GetFileSystemEntries($path).Count -eq 1) { Remove-Entry $mark }
    }
    # Never recursive: a folder that still holds something refuses.
    [IO.Directory]::Delete($path, $false)
  } catch { }
}
function Remove-Passing($pass, [string]$place) {
  if (-not (Test-Passing $pass $place)) { return }
  $beside = "$place.$($pass.Number)"
  # A key goes with its values, once what is under it is gone.
  if (Test-Key $place) { try { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($beside.Substring(6), $false) } catch { } }
  else { Remove-Tree $beside }
}

# A new pass. `$work` is the folder of everything it writes besides its report.
function New-Pass($places, [string]$work) {
  Assert-Root $work
  $number = [guid]::NewGuid().ToString('N')
  $journal = "$($places.Journal).$number"
  $link = Get-LinkAbove (Split-Path $journal)
  if ($link) { throw "This folder leads elsewhere: $link" }
  (New-Object IO.FileStream $journal, 'CreateNew').Dispose()
  [IO.File]::WriteAllText($journal, "$(Get-MarkText $number $journal)$work`r`n")
  [pscustomobject]@{ Number = $number; Journal = $journal; Work = $work; Places = $places }
}
# The passes that did not end. One killed right at its start has written nothing
# else yet: it has no work folder. A journal that says something else is not ours.
function Get-Passes($places) {
  $folder = Split-Path $places.Journal
  foreach ($file in [IO.Directory]::GetFileSystemEntries($folder, "$(Split-Path $places.Journal -Leaf).*")) {
    if ($file -cnotmatch $numbered) { continue }
    $about = New-Object IO.FileInfo $file
    if (-not $about.Exists -or $about.Length -gt 4096 -or (Get-LinkAbove $file)) { continue }
    $number = $file.Substring($file.Length - 32)
    $start = Get-MarkText $number $file
    $said = [IO.File]::ReadAllText($file)
    $work = $null
    if ($said) {
      if (-not $said.StartsWith($start, 'Ordinal')) { continue }
      $work = $said.Substring($start.Length).TrimEnd("`r", "`n")
      try { Assert-Root $work } catch { continue }
    }
    [pscustomobject]@{ Number = $number; Journal = $file; Work = $work; Places = $places }
  }
}
function Get-PassPlaces($pass) { @($pass.Places.Folders) + @($pass.Places.Keys) + @($pass.Work | Where-Object { $_ }) }
# What is still there and was made by this pass, under either name.
function Get-Mine($pass) {
  foreach ($place in Get-PassPlaces $pass) {
    if (Test-Mine $pass $place) { $place }
    if (Test-Passing $pass $place) { "$place.$($pass.Number)" }
  }
}
# Removes these places, or all of them. Works after a stop: it asks nothing of the
# guard. A file that is still open keeps its place whole: it is tried again.
function Clear-Mine($pass, [string[]]$these = (Get-PassPlaces $pass), [int]$tries = 20) {
  Assert-TestPlaces $pass.Places
  for ($try = 0; $try -lt $tries; $try++) {
    $left = @($these | Where-Object { (Test-Mine $pass $_) -or (Test-Passing $pass $_) })
    if (-not $left) { return }
    if ($try) { Start-Sleep -Milliseconds 250 }
    foreach ($place in $left) {
      Remove-Passing $pass $place
      if (Test-Mine $pass $place) { try { Move-Place $place "$place.$($pass.Number)"; Remove-Passing $pass $place } catch { } }
    }
  }
}
# The journal goes last: as long as something of this pass is there, it says so.
function Close-Pass($pass, [int]$tries = 20) {
  Clear-Mine $pass -tries $tries
  if (-not (Get-Mine $pass)) { [IO.File]::Delete($pass.Journal) }
}
