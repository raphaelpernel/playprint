# What the pass makes, deletes and refuses, on invented folders and keys. No
# window, no click, no key, and none of the places of an installed Playprint is
# written. Part of `npm test`, which runs its parts side by side: `test-all.ps1`.
#
#   steps       a pass killed after each of its steps
#   end, clean  what is not proven to be ours, at the end of a pass or with -Clean
#   rest        everything else
param([ValidateSet('all', 'steps', 'end', 'clean', 'rest')][string]$Part = 'all')
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\place.ps1"
$failures = 0
function Check([string]$what, [bool]$ok, [string]$detail = '') {
  if (-not $ok) { $script:failures++ }
  '{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" })
}
$work = New-Item -ItemType Directory "$env:TEMP\playprint-places-$PID"
$registry = "HKCU:\Software\playprint-places-$PID"

try {
  # Invented places, with neighbours whose names only look alike.
  $roots = @{ Local = "$work\local"; Roaming = "$work\roaming"; Programs = "$work\menu"; Desktop = "$work\bureau"; Registry = $registry }
  $invented = Get-TestPlaces $roots
  $uninstalls = Split-Path $invented.Keys[0]
  $travail = "$work\passage\travail"
  $folders = $invented.Folders + $travail
  $all = @($invented.Folders) + @($invented.Keys)
  $shell = New-Object -ComObject WScript.Shell
  function Set-Link([string]$file, [string]$target) { $link = $shell.CreateShortcut($file); $link.TargetPath = $target; $link.Save() }
  $kept = "$work\local\Playprint", "$work\local\fr.playprint.desktop", "$work\menu", "$work\menu\Dossier", "$work\bureau", "$work\local\Playprint Testing", "$work\local\Playprint Test.vieux", "$work\roaming\fr.playprint.desktop.testing", "$work\passage\travaux"
  New-Item -ItemType Directory -Force $kept | Out-Null
  foreach ($folder in $kept) { Set-Content "$folder\fichier.txt" 'x' }
  New-Item -Force (@("$uninstalls\Playprint", "$uninstalls\Playprint Testing") + $invented.Lists) | Out-Null
  foreach ($value in 'Playprint', 'Playprint Testing') { foreach ($list in $invented.Lists) { New-ItemProperty $list $value -Value 'x' | Out-Null } }
  $links = "$work\menu\Playprint.lnk", "$work\menu\Playprint Test 2.lnk", "$work\menu\Dossier\Playprint Test.lnk"
  foreach ($link in $links) { Set-Link $link $invented.Target }
  $neighbours = { -not ($kept | Where-Object { -not (Test-Path "$_\fichier.txt") }) -and (Test-Path "$uninstalls\Playprint") -and (Test-Path "$uninstalls\Playprint Testing") -and
    -not ($invented.Lists | Where-Object { -not (Test-Entry $_ 'Playprint') -or -not (Test-Entry $_ 'Playprint Testing') }) -and -not ($links | Where-Object { -not (Test-Path $_) }) }
  # What the setup and the app write in a place, once it is there.
  $fill = {
    foreach ($folder in $folders) { if (Test-There $folder) { New-Item -ItemType Directory -Force "$folder\sous" | Out-Null; Set-Content "$folder\sous\a.txt" 'x'; Set-Content "$folder\playprint-test.exe" 'x' } }
    foreach ($key in $invented.Keys) { if (Test-Path $key) { New-Item -Force "$key\Playprint Test" | Out-Null; New-ItemProperty $key DisplayName -Value 'x' -Force | Out-Null } }
  }
  $left = { @(Get-Left $invented $travail) }
  # The test's own tidying up, whoever made it.
  $wipe = {
    foreach ($one in & $left) {
      if ($one -match ' > Playprint Test$') { Remove-ItemProperty ($one -replace ' > .*') 'Playprint Test' }
      elseif (Test-Key $one) { Remove-Item -LiteralPath $one -Recurse -Force }
      else { Remove-Tree $one }
    }
  }
  $own = @{ App = "$work\local\Playprint\playprint.exe"; Entry = "$uninstalls\Playprint" }

  if ($Part -in 'all', 'rest') {
    # One pass, from its first file to its last.
    $pass = New-Pass $invented $travail
    Check 'The journal comes first, with a number of its own' (@(& $left).Count -eq 1 -and $pass.Number -cmatch '^[0-9a-f]{32}$' -and (New-Pass $invented $travail).Number -ne $pass.Number)
    [IO.File]::Delete(@(Get-Passes $invented | Where-Object Number -ne $pass.Number)[0].Journal)
    Add-Place $pass $travail
    Add-TestPlaces $pass $own
    Check 'Each place has its mark before anything else is in it' (-not ($all + $travail | Where-Object { -not (Test-Mine $pass $_) }) -and @(& $left).Count -eq 7)
    & $fill
    Clear-Mine $pass $all
    Check 'The places of one block go, the rest of the pass stays' (@(& $left).Count -eq 2 -and (Test-Mine $pass $travail))
    Add-TestPlaces $pass $own
    & $fill
    # Read only, and deeper than the usual limit of Windows.
    $deep = "\\?\$($invented.Folders[1])" + ("\$('d' * 100)" * 4)
    [void][IO.Directory]::CreateDirectory($deep)
    [IO.File]::WriteAllText("$deep\fichier.txt", 'x'); [IO.File]::SetAttributes("$deep\fichier.txt", 'ReadOnly')
    Close-Pass $pass
    Check 'At the end nothing of the pass is left' (-not (& $left)) ((& $left) -join ', ')
    Check 'The neighbours are all there' (& $neighbours)
  }

  # Killed after each of its steps, then `-Clean`, twice.
  $claimed = { $script:pass = New-Pass $invented $travail; Add-Place $pass $travail; Add-TestPlaces $pass $own; & $fill }
  $beside = { param($place) "$place.$($pass.Number)" }
  $steps = [ordered]@{
    'nothing' = { }
    'an empty journal' = { $script:pass = New-Pass $invented $travail; [IO.File]::WriteAllText($pass.Journal, '') }
    'the journal' = { $script:pass = New-Pass $invented $travail }
    'the work folder' = { $script:pass = New-Pass $invented $travail; Add-Place $pass $travail }
    'a folder without its mark' = { $script:pass = New-Pass $invented $travail; New-Item -ItemType Directory (& $beside $invented.Folders[0]) | Out-Null }
    'a mark that is still empty' = { $script:pass = New-Pass $invented $travail; $one = & $beside $travail; New-Item -ItemType Directory $one | Out-Null; [IO.File]::WriteAllText("$one\$markName", '') }
    'a marked folder without its name' = { & $claimed; Move-Place $invented.Folders[2] (& $beside $invented.Folders[2]) }
    'a key without its mark' = { $script:pass = New-Pass $invented $travail; New-Item -Force (& $beside $invented.Keys[0]) | Out-Null }
    'a marked key without its name' = { & $claimed; foreach ($key in $invented.Keys) { Move-Place $key (& $beside $key) } }
    'everything installed' = { & $claimed }
    'a deletion half done' = { & $claimed; $one = & $beside $invented.Folders[0]; Move-Place $invented.Folders[0] $one; Remove-Item -Recurse "$one\sous" }
    'a deletion almost done' = { & $claimed; foreach ($folder in $folders) { $one = & $beside $folder; Move-Place $folder $one; Remove-Item -Recurse "$one\*" } }
  }
  $bad = foreach ($step in $steps.Keys | Where-Object { $Part -in 'all', 'steps' }) {
    $pass = $null
    & $steps[$step]
    $dirty = [bool](& $left)
    $first = "$(Invoke-Clean $invented $travail)"
    $rest = & $left
    $second = "$(Invoke-Clean $invented $travail)"
    if ($rest -or $dirty -ne ($first -match '^Nettoyé') -or $second -cne 'Rien ne reste de la version de test.') { "$step [$rest] $first" }
    & $wipe
  }
  if ($Part -in 'all', 'steps') { Check 'The cleaning removes what a killed pass left, after every step, then finds nothing' (-not $bad -and (& $neighbours)) ($bad -join ' / ') }

  if ($Part -in 'all', 'rest') {
    # The same for real: a pass that makes and removes its places without rest is
    # killed at any moment. Four together, each in places of its own.
    $code = {
      param($scripts, $base, $registry)
      . "$scripts\place.ps1"
      $places = Get-TestPlaces @{ Local = "$base\local"; Roaming = "$base\roaming"; Programs = $base; Desktop = $base; Registry = $registry }
      [IO.File]::WriteAllText("$base\pret", '')
      while ($true) {
        $pass = New-Pass $places "$base\travail"
        Add-Place $pass "$base\travail"
        foreach ($one in @($places.Folders) + @($places.Keys)) { Add-Place $pass $one }
        foreach ($one in @($places.Folders)) { foreach ($i in 1..5) { [IO.File]::WriteAllText("$one\$i.txt", 'x') } }
        Close-Pass $pass
        [IO.File]::AppendAllText("$base\tours", 'x')
      }
    }
    $runs = foreach ($i in 1..4) {
      $base = "$work\tue$i"
      New-Item -ItemType Directory "$base\local", "$base\roaming" | Out-Null
      New-Item -Force "$registry\tue$i\Microsoft\Windows\CurrentVersion\Uninstall" | Out-Null
      $text = "& { $code } '$PSScriptRoot' '$base' '$registry\tue$i'"
      $one = Start-Process powershell.exe '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($text))) -NoNewWindow -PassThru -RedirectStandardOutput "$base\sortie.txt" -RedirectStandardError "$base\erreurs.txt"
      $null = $one.Handle
      @{ Base = $base; Registry = "$registry\tue$i"; Process = $one }
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (($runs | Where-Object { -not (Test-Path "$($_.Base)\tours") }) -and $clock.Elapsed.TotalSeconds -lt 30) { Start-Sleep -Milliseconds 20 }
    $caught = 0
    $bad = foreach ($one in $runs) {
      Start-Sleep -Milliseconds (Get-Random -Maximum 60)
      if ($one.Process.HasExited) { "$($one.Base): ended by itself" }
      $one.Process | Stop-Process -Force; [void]$one.Process.WaitForExit(3000)
      $places = Get-TestPlaces @{ Local = "$($one.Base)\local"; Roaming = "$($one.Base)\roaming"; Programs = $one.Base; Desktop = $one.Base; Registry = $one.Registry }
      if (Get-Left $places "$($one.Base)\travail") { $caught++ }
      [void](Invoke-Clean $places "$($one.Base)\travail")
      $rest = Get-Left $places "$($one.Base)\travail"
      if ($rest) { $rest -join ', ' }
    }
    Check 'Killed for real at any moment, it is cleaned as well' (-not $bad) "$caught of 4 left something. $($bad -join ' / ')"
  }

  # What nothing proves to be ours stays as it is, at the end of a pass, with
  # `-Clean`, and is named by both.
  $real = "$work\ailleurs\Playprint"
  New-Item -ItemType Directory "$real\sous" -Force | Out-Null
  Set-Content "$real\heures.txt" 'x'; Set-Content "$real\sous\heures.txt" 'x'
  $safe = { (Test-Path "$real\heures.txt") -and (Test-Path "$real\sous\heures.txt") }
  $target = $invented.Folders[0]
  # Another folder takes the place of ours while the pass runs.
  $swap = { param($text) Remove-Item -Recurse -Force $target; New-Item -ItemType Directory $target | Out-Null; Set-Content "$target\heures.txt" 'x'; if ($text) { [IO.File]::WriteAllText("$target\$markName", $text) } }
  $conflicts = [ordered]@{
    'a folder without a mark' = { & $swap; $target }
    'the mark of another number' = { & $swap (Get-MarkText ('0' * 32) $target); $target }
    'the mark of another place' = { & $swap (Get-MarkText $pass.Number $invented.Folders[1]); $target }
    'the same place in other letters' = { & $swap (Get-MarkText $pass.Number $target.ToUpper()); $target }
    'a junction to a folder that has our mark' = { [IO.File]::WriteAllText("$real\$markName", (Get-MarkText $pass.Number $target)); Remove-Item -Recurse -Force $target; New-Item -ItemType Junction $target -Value $real | Out-Null; $target }
    'a junction under our number' = { Clear-Mine $pass $target; [IO.File]::WriteAllText("$real\$markName", (Get-MarkText $pass.Number $target)); New-Item -ItemType Junction "$target.$($pass.Number)" -Value $real | Out-Null; "$target.$($pass.Number)" }
    'a junction that leads nowhere' = { Remove-Item -Recurse -Force $target; New-Item -ItemType Directory "$work\nulle-part" | Out-Null; New-Item -ItemType Junction $target -Value "$work\nulle-part" | Out-Null; [IO.Directory]::Delete("$work\nulle-part"); $target }
    'files under our number, without a mark' = { Clear-Mine $pass $target; New-Item -ItemType Directory "$target.$($pass.Number)" | Out-Null; Set-Content "$target.$($pass.Number)\heures.txt" 'x'; "$target.$($pass.Number)" }
    'another number' = { $one = "$target.$('0' * 32)"; New-Item -ItemType Directory $one | Out-Null; $one }
    'a key without a mark' = { Remove-Item -Recurse $invented.Keys[0]; New-Item $invented.Keys[0] | Out-Null; New-ItemProperty $invented.Keys[0] DisplayName -Value 'x' | Out-Null; $invented.Keys[0] }
    'a key with another mark' = { New-ItemProperty $invented.Keys[1] $markName -Value (Get-MarkText ('0' * 32) $invented.Keys[1]) -Force | Out-Null; $invented.Keys[1] }
    'a startup line, even of the test version' = { New-ItemProperty $invented.Lists[0] 'Playprint Test' -Value "`"$($invented.Target)`" --hidden" | Out-Null; "$($invented.Lists[0]) > Playprint Test" }
    'a shortcut, even to the test version' = { Set-Link $invented.Links[1] $invented.Target; $invented.Links[1] }
    'a work folder without a mark' = { Remove-Item -Recurse -Force $travail; New-Item -ItemType Directory $travail | Out-Null; Set-Content "$travail\heures.txt" 'x'; $travail }
    'a journal that says something else' = { $one = "$($invented.Journal).$('1' * 32)"; Set-Content $one 'x'; $one }
  }
  $bad = foreach ($name in $conflicts.Keys) {
    foreach ($how in 'end', 'clean' | Where-Object { $Part -in 'all', $_ }) {
      & $claimed
      $odd = & $conflicts[$name]
      $said = if ($how -eq 'end') { Close-Pass $pass 2; Get-Leftovers $invented $pass $travail } else { Invoke-Clean $invented $travail 2 }
      $rest = @(& $left)
      if ($rest.Count -ne 1 -or $rest[0] -cne $odd) { "$name, ${how}: [$($rest -join ', ')]" }
      if ("$said" -notmatch 'Laissé tel quel' -or "$said".IndexOf($odd) -lt 0) { "$name, $how, not named: $said" }
      if ($odd -notmatch ' > |\.lnk$|passage\.' -and -not (Test-Key $odd) -and -not (Get-LinkAbove $odd) -and $name -ne 'another number' -and -not (Test-Path "$odd\heures.txt")) { "$name, ${how}: emptied" }
      if (-not (& $safe)) { "$name, ${how}: went through the link" }
      & $wipe
      [IO.File]::Delete("$real\$markName")
    }
  }
  if ($Part -in 'all', 'end', 'clean') { Check 'What is not proven to be ours stays, at the end and with -Clean, and is named' (-not $bad -and (& $neighbours)) ($bad -join ' / ') }

  if ($Part -in 'all', 'rest') {
    # A folder above that leads elsewhere.
    & $claimed
    Rename-Item "$work\roaming" 'roaming-vrai'
    New-Item -ItemType Junction "$work\roaming" -Value "$work\roaming-vrai" | Out-Null
    [void](Invoke-Clean $invented $travail 2)
    $still = Test-Path "$($invented.Folders[2])\sous\a.txt"
    [IO.Directory]::Delete("$work\roaming"); Rename-Item "$work\roaming-vrai" 'roaming'
    $journal = Test-Path $pass.Journal
    [void](Invoke-Clean $invented $travail)
    Check 'Nothing is deleted through a folder that leads elsewhere' ($still -and (Test-Path "$work\roaming\fr.playprint.desktop.testing\fichier.txt"))
    & $wipe

    # Links inside our own places: they go, what they point to stays.
    & $claimed
    New-Item -ItemType Junction "$($invented.Folders[1])\sous\lien" -Value $real | Out-Null
    # Windows may refuse symbolic links to an ordinary account.
    $linked = try { New-Item -ItemType SymbolicLink "$travail\dossier" -Value $real -ErrorAction Stop | Out-Null; New-Item -ItemType SymbolicLink "$travail\fichier" -Value "$real\heures.txt" -ErrorAction Stop | Out-Null; $true } catch { $false }
    Close-Pass $pass
    Check 'A link inside a place of ours goes, and what it points to survives' ((& $safe) -and -not (& $left)) $(if (-not $linked) { 'symbolic links not tried: Windows refuses to make one here' })

    # A file that a program still holds.
    & $claimed
    $open = [IO.File]::Open("$travail\sous\a.txt", 'Open', 'Read', 'None')
    Close-Pass $pass 2
    $said = "$(Get-Leftovers $invented $pass $travail)"
    Check 'A place that is still open stays with its mark, and its files are named' ((Test-Mine $pass $travail) -and (Test-Path $pass.Journal) -and $said -match '^Fait par un passage' -and $said -match 'sous\\a\.txt' -and @(& $left).Count -eq 2) $said
    $open.Close()
    [void](Invoke-Clean $invented $travail)
    Check 'The next cleaning removes it' (-not (& $left))

    # The same once it was renamed: what is left of it must still say whose it is.
    & $claimed
    Move-Place $travail "$travail.$($pass.Number)"
    $open = [IO.File]::Open("$travail.$($pass.Number)\sous\a.txt", 'Open', 'Read', 'None')
    Close-Pass $pass 2
    $marked = Test-Passing $pass $travail
    $open.Close()
    [void](Invoke-Clean $invented $travail)
    Check 'A deletion that is stopped keeps the mark until the end' ($marked -and -not (& $left))

    # A place that somebody makes in the meantime.
    $pass = New-Pass $invented $travail
    New-Item -ItemType Directory $target | Out-Null; Set-Content "$target\heures.txt" 'x'
    $bad = @(
      if (-not $(try { Add-TestPlaces $pass $own; $false } catch { $true })) { 'accepted' }
      # Right between the look and the last step.
      $marked = "$target.$($pass.Number)"
      New-Item -ItemType Directory $marked | Out-Null; [IO.File]::WriteAllText("$marked\$markName", (Get-MarkText $pass.Number $target))
      if (-not $(try { Move-Place $marked $target; $false } catch { $true })) { 'moved over' }
      New-Item -Force $invented.Keys[0], (& $beside $invented.Keys[0]) | Out-Null
      if (-not $(try { Move-Place (& $beside $invented.Keys[0]) $invented.Keys[0]; $false } catch { $true })) { 'key moved over' }
    )
    Close-Pass $pass
    Check 'A place that is taken is never written nor deleted' (-not $bad -and (Test-Path "$target\heures.txt") -and (Get-ChildItem $target).Count -eq 1 -and (& $left).Count -eq 2) ($bad -join ', ')
    & $wipe

    # One place changed among the right ones: refused, and nothing is deleted.
    & $claimed
    $bad = foreach ($kind in 'Folders', 'Links', 'Journal') {
      $wrong = Get-TestPlaces $roots
      $wrong[$kind] = @("$work\local\Playprint")
      $other = [pscustomobject]@{ Number = $pass.Number; Journal = $pass.Journal; Work = $travail; Places = $wrong }
      if (-not $(try { Clear-Mine $other -tries 1; $false } catch { $true }) -or -not (Test-Mine $pass $target)) { $kind }
    }
    Close-Pass $pass
    Check 'Another place than those of the test version is refused' (-not $bad -and (& $neighbours)) ($bad -join ', ')

    # Where everything starts from.
    $before = $env:LOCALAPPDATA
    try {
      $bad = foreach ($base in '', 'relatif', '\racine', 'C:', 'C:\', 'C:relatif', '\\serveur\partage', "$work\local\..\local", "$work/local") {
        $env:LOCALAPPDATA = $base
        if (-not $(try { [void](Get-TestPlaces); $false } catch { $true })) { "environment '$base'" }
        $other = $roots.Clone(); $other.Local = $base
        if (-not $(try { [void](Get-TestPlaces $other); $false } catch { $true })) { "root '$base'" }
        if (-not $(try { Remove-Tree $base; $false } catch { $true })) { "deletion '$base'" }
        if (-not $(try { [void](New-Pass $invented $base); $false } catch { $true })) { "work '$base'" }
      }
    } finally { $env:LOCALAPPDATA = $before }
    Check 'An empty, relative or incomplete base is refused' (-not $bad -and -not (& $left)) ($bad -join ', ')
    $places = Get-TestPlaces
    $player = Get-PlayerPlaces
    Check 'The real places are those of the test identity only' (-not (@($places.Folders) + @($places.Keys) | Where-Object { $_ -in $player.App, $player.Entry, $player.Data -or $player.App.StartsWith("$_\") -or $player.Data.StartsWith("$_\") }))

    # Where the test version may be installed.
    $say = { param($where) New-ItemProperty $own.Entry UninstallString -Value "`"$where\uninstall.exe`"" -Force | Out-Null }
    & $say "$work\local\Playprint"
    Check 'The free place of the test version is accepted' (-not (Get-SpotRefusal $invented $own))
    $taken = [ordered]@{
      'a folder' = { New-Item -ItemType Directory $invented.Folders[2] | Out-Null }
      'a key' = { New-Item -Force $invented.Keys[1] | Out-Null }
      'a startup line' = { New-ItemProperty $invented.Lists[1] 'Playprint Test' -Value 'x' | Out-Null }
      'a shortcut' = { [IO.File]::WriteAllText($invented.Links[1], '') }
    }
    $bad = foreach ($one in $taken.Keys) {
      & $taken[$one]
      if ("$(Get-SpotRefusal $invented $own)" -notmatch 'déjà prise') { $one }
      & $wipe
    }
    Check 'It is refused when anything of that name is already there' (-not $bad) ($bad -join ', ')
    $bad = foreach ($where in $invented.Folders[0], $invented.Folders[0].ToUpper(), "$($invented.Folders[0])\dedans", "$work\local") {
      & $say $where
      if (-not (Get-SpotRefusal $invented $own)) { $where }
    }
    & $say "$work\local\Playprint"
    if (-not (Get-SpotRefusal $invented @{ App = "$($invented.Folders[0])\playprint.exe"; Entry = $own.Entry })) { $bad += 'its program' }
    Check 'And when the installed Playprint is there, inside or above' (-not $bad) ($bad -join ', ')
    $wrong = Get-TestPlaces $roots; $wrong.Folders = @("$work\local\Playprint", $wrong.Folders[1], $wrong.Folders[2])
    Check 'Another folder than its own is refused' ([bool](Get-SpotRefusal $wrong $own))
    New-Item -ItemType Junction "$work\lien" -Value "$work\local" | Out-Null
    $through = $roots.Clone(); $through.Local = "$work\lien"
    Check 'So is one behind a link' ((Get-SpotRefusal (Get-TestPlaces $through) $own) -match 'mène ailleurs')
    [IO.Directory]::Delete("$work\lien")
    New-Item -Force $invented.Keys[0] | Out-Null
    $is = { param($where) New-ItemProperty $invented.Keys[0] UninstallString -Value "`"$where\uninstall.exe`"" -Force | Out-Null; Test-Spot $invented }
    $without = & $is $invented.Folders[0]
    New-Item -ItemType Directory $invented.Folders[0] | Out-Null; Set-Content $invented.Target 'x'
    Check 'What was installed must be there, and nowhere else' ((& $is $invented.Folders[0]) -and -not $without -and -not (& $is "$work\local\Playprint"))
    & $wipe
    # The setups of the try: their commit, and each of their files.
    $commit = 'a' * 40
    $try = "$work\essai"
    $seal = {
      param($webview = '')
      if (Test-Path $try) { Remove-Item -Recurse $try }
      New-Item -ItemType Directory $try | Out-Null
      $files = [ordered]@{}
      foreach ($name in $tryFiles) {
        [IO.File]::WriteAllText("$try\$name", $(if ($name -like '*.nsi') { "!define VERSION `"9`"`r`n!define INSTALLWEBVIEW2MODE `"$webview`"`r`n" } else { "contenu de $name" }))
        $files[$name] = (Get-FileHash -LiteralPath "$try\$name").Hash.ToLower()
      }
      [IO.File]::WriteAllText("$try\essai.json", (@{ commit = $commit; files = $files } | ConvertTo-Json))
    }
    & $seal
    Check 'The setups of this very commit are accepted' (-not (Get-SourceRefusal $try $commit))
    $bad = @("$commit modified", ('b' * 40), '') | Where-Object { "$(Get-SourceRefusal $try $_)" -notmatch 'exactement de ce commit' }
    Check 'Those of another commit, or of modified sources, are refused' (-not $bad) ($bad -join ', ')
    $bad = foreach ($name in $tryFiles) {
      $was = [IO.File]::ReadAllText("$try\$name")
      [IO.File]::WriteAllText("$try\$name", "$was ")
      if ("$(Get-SourceRefusal $try $commit)" -notmatch 'a changé') { "$name, changed" }
      [IO.File]::Delete("$try\$name")
      if ("$(Get-SourceRefusal $try $commit)" -notmatch 'Il manque') { "$name, missing" }
      [IO.File]::WriteAllText("$try\$name", $was)
    }
    Check 'One byte changed, or one file missing, is enough to refuse' (-not $bad) ($bad -join ', ')
    & $seal 'downloadBootstrapper'
    Check 'A setup that would bring WebView is refused' ((Get-SourceRefusal $try $commit) -match 'WebView2')
    [IO.File]::WriteAllText("$try\essai.json", '{')
    $unreadable = Get-SourceRefusal $try $commit
    [IO.File]::Delete("$try\essai.json")
    Check 'So are setups without a list that can be read' ($unreadable -and (Get-SourceRefusal $try $commit))

    # WebView, as Tauri's setup looks for it.
    $webviews = "$registry\a", "$registry\b"
    New-Item $webviews | Out-Null
    $none = [bool](Get-WebviewRefusal ($webviews + "$registry\absent"))
    New-ItemProperty $webviews[0] pv -Value '' | Out-Null; New-ItemProperty $webviews[1] pv -Value '0.0.0.0' | Out-Null
    $empty = [bool](Get-WebviewRefusal $webviews)
    New-ItemProperty $webviews[1] pv -Value '130.0.1.2' -Force | Out-Null
    Check 'Without WebView the pass is refused' ($none -and $empty -and -not (Get-WebviewRefusal $webviews))
    # In a program of its own: this one keeps its environment.
    $env:PLAYPRINT_TEST_DOWNLOADS = '1'; $env:PLAYPRINT_TEST_STORES = 'x'; $env:WEBVIEW2_USER_DATA_FOLDER = 'x'; $env:HTTP_PROXY = $env:https_proxy = $env:ALL_PROXY = 'http://192.0.2.1:1'; $env:NO_PROXY = 'x'
    $code = ". '$PSScriptRoot\place.ps1'; Clear-TestEnvironment; Get-ChildItem Env: | Where-Object Name -match '^(PLAYPRINT|WEBVIEW2)_|^(HTTP|HTTPS|ALL|NO)_PROXY$' | ForEach-Object { `$_.Name + '=' + `$_.Value }; `$env:Path.Length -gt 0"
    $seen = powershell -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))
    foreach ($one in 'PLAYPRINT_TEST_DOWNLOADS', 'PLAYPRINT_TEST_STORES', 'WEBVIEW2_USER_DATA_FOLDER', 'HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY', 'NO_PROXY') { [Environment]::SetEnvironmentVariable($one, $null) }
    Check 'What the terminal gave is cleared, and this PC is asked without a proxy' (($seen -join ' ') -ceq 'NO_PROXY=127.0.0.1,localhost True') ($seen -join ' ')
    Check 'The page is sent nowhere' ((Get-WebviewArguments 9333) -match '--proxy-server=http://127\.0\.0\.1:9 ' -and (Get-WebviewArguments 9333) -match 'port=9333 ')

    # The installed Playprint, before and after.
    $player = @{ App = "$work\local\Playprint\fichier.txt"; Entry = "$uninstalls\Playprint"; Memory = "$registry\Memory"; Lists = $invented.Lists; Links = @("$work\menu"); Data = "$work\local\fr.playprint.desktop\fichier.txt" }
    $before = Get-PlayerState $player @()
    Check 'Nothing moved' (-not (Compare-PlayerState $before (Get-PlayerState $player @())))
    Check 'What the report says of it holds no path' ((Write-PlayerState $before) -match 'données : présentes, ouvert : non' -and (Write-PlayerState $before) -notmatch '\\')
    Set-Content $player.Data 'xx'
    Check 'Its data written is reported' ((Compare-PlayerState $before (Get-PlayerState $player @())) -eq 'data written')
    $before = Get-PlayerState $player @()
    Set-Content "$($player.Data)-wal" 'x'
    Check 'So is the file beside it' ((Compare-PlayerState $before (Get-PlayerState $player @())) -eq 'data written')
    $before = Get-PlayerState $player @()
    Check 'Started during the pass, it is reported' ((Compare-PlayerState $before (Get-PlayerState $player @(7))) -eq 'running')
    $open = Get-PlayerState $player @(7)
    Set-Content $player.Data 'xxx'
    $moved = @(Compare-PlayerState $open (Get-PlayerState $player @(7)))
    Check 'Running from the start excuses nothing' ($moved -contains 'data written' -and $moved -contains 'running')
    $before = Get-PlayerState $player @()
    Set-Content $player.App 'xx'
    Remove-ItemProperty $invented.Lists[0] 'Playprint'
    Remove-Item "$work\menu\Playprint.lnk"
    New-Item -Force "$($player.Memory)\Playprint Test" | Out-Null
    $moved = @(Compare-PlayerState $before (Get-PlayerState $player @()))
    Check 'Program, startup entry, setup memory and shortcut are reported' (-not (Compare-Object $moved 'program', 'startup entry', 'setup memory', 'shortcuts')) ($moved -join ', ')
  }
} finally {
  if ($runs) { $runs.Process | Where-Object { -not $_.HasExited } | Stop-Process -Force }
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
  if (Test-Path $registry) { Remove-Item -Recurse -Force $registry }
}
"`n$failures failure(s)"
exit $failures
