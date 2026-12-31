# The guard and the tidying up of the pass, with simulated inputs. No window, no
# click, no key, and none of the places of an installed Playprint is written.
# Part of `npm test`, about ten seconds.
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing -Path "$PSScriptRoot\..\guard.cs", "$PSScriptRoot\..\windows.cs", "$PSScriptRoot\fake.cs"
. "$PSScriptRoot\place.ps1"
$failures = 0
function Check([string]$what, [bool]$ok, [string]$detail = '') {
  if (-not $ok) { $script:failures++ }
  '{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" })
}
function Test-Stopped([scriptblock]$action) { try { & $action; $false } catch { "$_" -match 'STOPPED' } }
$work = New-Item -ItemType Directory "$env:TEMP\playprint-pass-$PID"
$registry = "HKCU:\Software\playprint-pass-$PID"

try {
  # A person, while the script waits for something long.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60, $desk.LastInput())
  $desk.PersonIn(300)
  $clock = [Diagnostics.Stopwatch]::StartNew()
  $stopped = Test-Stopped { [Guard]::Rest(20000) }
  $ms = $clock.ElapsedMilliseconds - 300
  Check 'Someone comes: the script stops in less than two seconds' ($stopped -and $ms -lt 2000) "$ms ms"
  $clock.Restart(); while ($desk.Left -eq 0 -and $clock.ElapsedMilliseconds -lt 2000) { Start-Sleep -Milliseconds 10 }
  Check 'The windows are closed once' ($desk.Left -eq 1)
  $sent = $desk.Sent
  Check 'Nothing is clicked afterwards' ((Test-Stopped { [Guard]::Do({ $desk.Input() }) }) -and $desk.Sent -eq $sent)
  [Guard]::Stop()
  Check 'Not even once the watch is over' ((Test-Stopped { [Guard]::Do({ $desk.Input() }) }) -and $desk.Sent -eq $sent)

  # The script waits outside of the guard: the watch does not need it.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60, $desk.LastInput())
  $desk.PersonIn(100)
  Start-Sleep -Milliseconds 1500
  Check 'It also stops when the script is busy elsewhere' ($desk.Left -eq 1 -and $desk.LeftAfter -lt 1000) "$($desk.LeftAfter) ms"
  [Guard]::Stop()

  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60, $desk.LastInput())
  for ($i = 0; $i -lt 40; $i++) { [Guard]::Do({ $desk.Input() }); [Guard]::Rest(15) }
  Check 'Its own clicks do not stop it' (-not [Guard]::Reason -and $desk.Sent -eq 40)
  $desk.DelayMs = 120
  [Guard]::Do({ $desk.Input() }); [Guard]::Rest(200)
  Check 'Nor a click that Windows notes late' (-not [Guard]::Reason)
  $desk.DelayMs = 0
  # In the middle of a drag, just before the next move.
  $desk.Person()
  Check 'Someone between two of its own clicks is seen' (Test-Stopped { [Guard]::Do({ $desk.Input() }) })
  Check 'And the click is not sent' ($desk.Sent -eq 41)
  [Guard]::Stop()

  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 1, $desk.LastInput())
  Check 'It stops when it takes too long' ((Test-Stopped { [Guard]::Rest(5000) }) -and [Guard]::Reason -match 'longer')
  [Guard]::Stop()
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60, $desk.LastInput())
  $desk.Silent = $true
  Check 'It stops when Windows no longer answers' (Test-Stopped { [Guard]::Rest(5000) })
  [Guard]::Stop()

  # Someone who comes back while the PC is being looked at, before the watch.
  $desk = New-Object FakeDesk
  $first = $desk.LastInput()
  $desk.Person()
  Check 'Someone who came back during the first checks is seen' ((Test-Stopped { [Guard]::Start($desk, 60, $first) }) -and $desk.Left -eq 1)
  Check 'Nothing is clicked then' ((Test-Stopped { [Guard]::Do({ $desk.Input() }) }) -and $desk.Sent -eq 0)
  [Guard]::Stop()
  Check 'The watch cannot start without that first input' ([Guard].GetMethods().Where({ $_.Name -eq 'Start' }).Count -eq 1)
  # Something that is not ours: the same stop as for a person.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60, $desk.LastInput())
  Check 'A stop asked by the pass itself is one for good' ((Test-Stopped { [Guard]::Halt('a stranger.') }) -and [Guard]::Reason -ceq 'a stranger.' -and $desk.Left -eq 1 -and (Test-Stopped { [Guard]::Check() }))
  [Guard]::Stop()

  # Whatever is pressed when someone comes is released. No real input: an
  # invented hand notes what would be sent.
  $gestures = [ordered]@{
    'left click' = @({ [Win]::Click(10, 10, $false) }, 1, 25)
    'right click' = @({ [Win]::Click(10, 10, $true) }, 1, 25)
    'second click of a double click' = @({ [Win]::DoubleClick(10, 10) }, 2, 20)
    'start of a drag' = @({ [Win]::Drag(10, 10, 50, 50) }, 1, 60)
    'middle of a drag' = @({ [Win]::Drag(10, 10, 50, 50) }, 1, 300)
    'key held' = @({ [Guard]::Do({ [Hand]::Down(0x11) }); [Guard]::Rest(500); [Guard]::Do({ [Hand]::Up(0x11) }) }, 1, 100)
  }
  $bad = foreach ($name in $gestures.Keys) {
    $desk = New-Object FakeDesk
    $desk.Closes = $true
    $hand = New-Object FakeHand $desk
    $hand.At = $gestures[$name][1]; $hand.After = $gestures[$name][2]
    [Hand]::One = $hand
    [Guard]::Start($desk, 60, $desk.LastInput())
    $stopped = Test-Stopped $gestures[$name][0]
    $limit = [Diagnostics.Stopwatch]::StartNew(); while ($desk.Left -eq 0 -and $limit.ElapsedMilliseconds -lt 2000) { Start-Sleep -Milliseconds 5 }
    [Guard]::Stop()
    if (-not $stopped -or $hand.Held) { "$name (stopped $stopped, held $($hand.Held))" }
  }
  Check 'A button or a key held when someone comes is released' (-not $bad) ($bad -join ', ')
  # Without anyone, each is released once and nothing is left to release.
  $desk = New-Object FakeDesk
  $hand = New-Object FakeHand $desk
  [Hand]::One = $hand
  [Guard]::Start($desk, 60, $desk.LastInput())
  [Win]::Click(10, 10, $true); [Win]::Click(10, 10, $false)
  $sent = $desk.Sent
  [Hand]::Release()
  Check 'Two clicks: nothing stays held, nothing more is sent' ($hand.Held -eq 0 -and $hand.Presses -eq 2 -and $desk.Sent -eq $sent)
  [Guard]::Stop()

  # Real processes, without a window. One is there before the pass begins.
  $ping = "$env:SystemRoot\System32\PING.EXE"
  $strange = "playprint-essai-$PID"
  Copy-Item $ping "$work\$strange.exe"
  New-Item -ItemType Directory "$work\ailleurs", "$work\ici" | Out-Null
  foreach ($one in 'ailleurs', 'ici') { Copy-Item $ping "$work\$one\$strange.exe" }
  # Started by Windows' own service, it never belongs to our job.
  $quiet = ([wmiclass]'Win32_ProcessStartup').CreateInstance()
  $quiet.ShowWindow = 0; $quiet.CreateFlags = 8 # No console at all.
  $outsider = [int]([wmiclass]'Win32_Process').Create("`"$work\$strange.exe`" -n 60 127.0.0.1", "$work", $quiet).ProcessId
  [Own]::Begin()
  Copy-Item $ping "$work\essai-setup.exe"
  Copy-Item $ping "$work\essai.exe"
  $start = { param($file) $one = Start-Process $file '-n 60 127.0.0.1' -NoNewWindow -PassThru -RedirectStandardOutput "$work\$([guid]::NewGuid()).txt"; $null = $one.Handle; $one }
  # Which programs of a name are ours.
  $named = { param($paths) $desk = New-Object FakeDesk; $script:desk = $desk; [Guard]::Start($desk, 60, $desk.LastInput()); try { [Own]::Named($strange, $paths) } finally { [Guard]::Stop() } }
  Check 'A program that the pass did not start stops it, even at the right place' ((Test-Stopped { & $named @("$work\$strange.exe") }) -and [Guard]::Reason -match $strange -and $desk.Left -eq 1)
  [void][Own]::Close()
  $alive = Get-Process -Id $outsider -ErrorAction SilentlyContinue
  Check 'That program is not touched' ([bool]$alive)
  if ($alive) { $alive | Stop-Process -Force; [void]$alive.WaitForExit(3000) }
  $mine = & $start "$work\ici\$strange.exe"
  Check 'One of ours is recognised by its number and its path' ("$(& $named @("$work\ici\$strange.exe"))" -eq $mine.Id -and "$(& $named @("$work\ICI\"))" -eq $mine.Id)
  Check 'One of ours at another place stops the pass' ((Test-Stopped { & $named @("$work\ailleurs\$strange.exe") }) -and [Guard]::Reason -match $strange)
  Check 'A place is a whole one, not the beginning of its name' (Test-Stopped { & $named @("$work\ic") })
  $mine | Stop-Process -Force; [void]$mine.WaitForExit(3000)
  Check 'One that has just ended is nobody' (-not (& $named @("$work\ici\")))
  # The window of someone else is neither captured nor brought to the front. The
  # desktop of Windows stands for it: it is only asked whose it is.
  $desk = New-Object FakeDesk; $hand = New-Object FakeHand $desk; [Hand]::One = $hand
  $other = [Win]::Desktop()
  $bad = foreach ($what in { [Win]::Focus($other) }, { [Win]::Shot($other, "$work\autre.png") }) {
    [Guard]::Start($desk, 60, $desk.LastInput())
    if (-not (Test-Stopped $what)) { "$what" }
    [Guard]::Stop()
  }
  Check 'The window of another program is refused' (-not $bad -and $hand.Presses -eq 0 -and -not (Test-Path "$work\autre.png")) ($bad -join ', ')
  $program = & $start "$work\essai.exe"
  $setup = & $start "$work\essai-setup.exe"
  $stranger = [Own]::Pids().Count
  [Own]::Installing = $true
  $desk = New-Object FakeDesk
  $desk.Closes = $true
  [Guard]::Start($desk, 60, $desk.LastInput())
  $desk.PersonIn(0)
  $gone = $program.WaitForExit(2000)
  Start-Sleep -Milliseconds 200
  Check 'A stop ends what the pass started' ($gone -and $stranger -eq 2) "$($desk.LeftAfter) ms"
  Check 'A silent setup is left to finish' (-not $setup.HasExited)
  [Guard]::Stop()
  [Own]::Installing = $false
  [void][Own]::Close()
  Check 'Then nothing is left running' ($setup.WaitForExit(2000) -and [Own]::Pids().Count -eq 0)

  # The script itself is killed: Windows ends its processes.
  $child = "Add-Type -ReferencedAssemblies System.Drawing -Path '$PSScriptRoot\..\guard.cs'; [Own]::Begin(); (Start-Process '$work\essai.exe' '-n 60 127.0.0.1' -NoNewWindow -PassThru -RedirectStandardOutput '$work\enfant.txt').Id | Set-Content '$work\pid'; Start-Sleep 60"
  $script = Start-Process powershell.exe '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($child))) -NoNewWindow -PassThru
  $clock.Restart(); while (-not (Get-Content "$work\pid" -ErrorAction SilentlyContinue) -and $clock.Elapsed.TotalSeconds -lt 20) { Start-Sleep -Milliseconds 100 }
  $orphan = Get-Process -Id ([int](Get-Content "$work\pid"))
  $script | Stop-Process -Force
  Check 'A killed script leaves no process behind' ($orphan.WaitForExit(3000))

  # When it must not start.
  Check 'Nobody there: it may start' (-not (Get-Refusal 'nobody' $false 120))
  $cases = @(('game', $false, 900), ('launcher', $false, 900), ('unknown', $false, 900), ('', $false, 900), ('Nobody', $false, 900), ('nobody', $true, 900), ('nobody', $false, 119.9), ('nobody', $false, 0))
  Check 'A game, a launcher, a full screen, a recent input or no answer: refused' (-not ($cases | Where-Object { -not (Get-Refusal $_[0] $_[1] $_[2]) }))

  # The installed Playprint, here a windowless program of the same name.
  Copy-Item $ping "$work\playprint.exe"
  $already = Get-PlayerProcesses
  $named = & $start "$work\playprint.exe"
  $seen = Get-PlayerProcesses
  Check 'The installed Playprint is seen when it runs' ($named.Id -in $seen -and $named.Id -notin $already)
  $said = Get-Refusal 'nobody' $false 900 $seen
  Check 'The pass is then refused, in plain words, before any other reason' ($said -match 'Playprint est ouvert.*Quitter' -and (Get-Refusal 'game' $true 0 $seen) -ceq $said)
  $named | Stop-Process -Force
  [void]$named.WaitForExit(2000)
  # The real command, `-Check` included, asks with these processes.
  Check 'The pass asks before it starts' ((Get-Content "$PSScriptRoot\..\pass.ps1" -Raw) -match '(?s)Get-Refusal [^\r\n]*\(Get-PlayerProcesses\).*\$obstacle = Get-Obstacle\s+if \(\$obstacle\)[^\r\n]*Exit-Pass 2 \}\s+if \(\$onlyCheck\)')

  # Tidying up, in invented places.
  $roots = @{ Local = "$work\local"; Roaming = "$work\roaming"; Programs = "$work\menu"; Desktop = "$work\bureau"; Registry = $registry }
  $invented = Get-TestPlaces $roots
  $uninstalls = Split-Path $invented.Keys[0]
  # Names that only look alike are somebody else's.
  $kept = "$work\local\Playprint", "$work\local\fr.playprint.desktop", "$work\menu", "$work\menu\Dossier", "$work\bureau", "$work\local\Playprint Testing", "$work\local\fr.playprint.desktop.testing"
  $shell = New-Object -ComObject WScript.Shell
  function Set-Link([string]$file, [string]$target) { $link = $shell.CreateShortcut($file); $link.TargetPath = $target; $link.Save() }
  New-Item -ItemType Directory -Force ($invented.Folders + $kept) | Out-Null
  foreach ($folder in $invented.Folders + $kept) { Set-Content "$folder\fichier.txt" 'x' }
  New-Item -Force ($invented.Keys + "$uninstalls\Playprint" + "$uninstalls\Playprint Testing" + $invented.Lists) | Out-Null
  foreach ($value in 'Playprint', 'Playprint Test', 'Playprint Testing') {
    foreach ($list in $invented.Lists) { New-ItemProperty $list $value -Value 'x' | Out-Null }
  }
  $links = "$work\menu\Playprint.lnk", "$work\menu\Playprint Testing.lnk", "$work\menu\Playprint Test 2.lnk", "$work\menu\Dossier\Playprint Test.lnk"
  # Even when they start the test program.
  foreach ($link in $links + $invented.Links[0]) { Set-Link $link $invented.Target }
  # The exact name, for another program.
  Set-Link $invented.Links[1] "$work\local\Playprint Testing\playprint-test.exe"
  Check 'It sees everything that is left' (@(Get-Left $invented).Count -eq 9)
  Clear-Places $invented 2
  Check 'A shortcut of that name which starts something else stays, and is reported' ((Test-Path $invented.Links[1]) -and "$(Get-Left $invented)" -ceq $invented.Links[1])
  Set-Content $invented.Links[1] 'x'
  Clear-Places $invented 2
  Check 'So does one that cannot be read' (Test-Path $invented.Links[1])
  Set-Link $invented.Links[1] $invented.Target
  Clear-Places $invented
  Check 'It leaves nothing of the test identity' (-not (Get-Left $invented))
  Check 'It leaves the rest alone' (-not ($kept | Where-Object { -not (Test-Path "$_\fichier.txt") }) -and (Test-Path "$uninstalls\Playprint") -and (Test-Entry $invented.Lists[0] 'Playprint') -and (Test-Entry $invented.Lists[1] 'Playprint') -and -not ($links | Where-Object { -not (Test-Path $_) }))
  Check 'Similar names stay, in the folders, the keys, the startup lists and the shortcuts' ((Test-Path "$uninstalls\Playprint Testing") -and -not ($invented.Lists | Where-Object { -not (Test-Entry $_ 'Playprint Testing') }) -and (Test-Path "$work\menu\Playprint Testing.lnk") -and (Test-Path "$work\local\Playprint Testing\fichier.txt"))
  # One place changed among the right ones: refused, and nothing is deleted.
  function Test-Refused([string]$kind, $value) {
    $wrong = Get-TestPlaces $roots
    $wrong[$kind] = $value
    New-Item -ItemType Directory -Force $invented.Folders[0] | Out-Null
    $refused = try { Clear-Places $wrong 1; $false } catch { $true }
    $refused -and (Test-Path $invented.Folders[0])
  }
  Check 'A place of the installed Playprint is refused' ((Test-Refused 'Folders' @("$work\local\Playprint")) -and (Test-Path "$work\local\Playprint\fichier.txt"))
  Check 'So is its shortcut' ((Test-Refused 'Links' @($links[0])) -and (Test-Path $links[0]))
  Check 'So is the right last name in another folder' (Test-Refused 'Folders' @("$work\ailleurs\Playprint Test", $invented.Folders[1], $invented.Folders[2]))
  Clear-Places $invented

  # Where everything starts from.
  $kept = $env:LOCALAPPDATA
  try {
    $bad = foreach ($base in '', 'relatif', '\racine', 'C:', 'C:\', 'C:relatif', '\\serveur\partage', "$work\local\..\local", "$work/local") {
      $env:LOCALAPPDATA = $base
      if (-not $(try { [void](Get-TestPlaces); $false } catch { $true })) { "environment '$base'" }
      $other = $roots.Clone(); $other.Local = $base
      if (-not $(try { [void](Get-TestPlaces $other); $false } catch { $true })) { "root '$base'" }
      if (-not $(try { Remove-Tree $base; $false } catch { $true })) { "deletion '$base'" }
    }
  } finally { $env:LOCALAPPDATA = $kept }
  Check 'An empty, relative or incomplete base is refused' (-not $bad) ($bad -join ', ')

  # Links towards a folder named like the real one, which must survive.
  $real = "$work\ailleurs\Playprint"
  New-Item -ItemType Directory "$real\sous" -Force | Out-Null
  Set-Content "$real\heures.txt" 'x'; Set-Content "$real\sous\heures.txt" 'x'
  $safe = { (Test-Path "$real\heures.txt") -and (Test-Path "$real\sous\heures.txt") }
  New-Item -ItemType Junction $invented.Folders[0] -Value $real | Out-Null
  New-Item -ItemType Directory "$($invented.Folders[1])\a" | Out-Null
  New-Item -ItemType Junction "$($invented.Folders[1])\a\lien" -Value $real | Out-Null
  New-Item -ItemType Junction $invented.Folders[2] -Value "$work\nulle-part" -ErrorAction SilentlyContinue | Out-Null
  Clear-Places $invented
  Check 'A junction is removed, at the folder or inside it, and what it points to survives' ((& $safe) -and -not (Get-Left $invented))
  # Windows may refuse symbolic links to an ordinary account.
  $linked = try { New-Item -ItemType Directory $invented.Folders[1] | Out-Null; New-Item -ItemType SymbolicLink "$($invented.Folders[1])\dossier" -Value $real -ErrorAction Stop | Out-Null; New-Item -ItemType SymbolicLink "$($invented.Folders[1])\fichier" -Value "$real\heures.txt" -ErrorAction Stop | Out-Null; $true } catch { $false }
  Clear-Places $invented
  Check 'So is a symbolic link' ((& $safe) -and -not (Get-Left $invented)) $(if (-not $linked) { 'not tried: Windows refuses to make one here' })
  # Read only, and deeper than the usual limit of Windows.
  $deep = "\\?\$($invented.Folders[1])" + ("\$('d' * 100)" * 4)
  [void][IO.Directory]::CreateDirectory($deep)
  [IO.File]::WriteAllText("$deep\fichier.txt", 'x')
  [IO.File]::SetAttributes("$deep\fichier.txt", 'ReadOnly')
  Clear-Places $invented
  Check 'A deep folder and a read only file go too' (-not (Get-Left $invented))

  # What a pass killed at any step may leave, then `-Clean` twice. The number of a
  # dead script, once written in a journal, no longer decides anything.
  $out = "$work\passage"
  $steps = [ordered]@{
    'nothing' = { }
    'a setup half done' = { New-Item -ItemType Directory $invented.Folders[0] | Out-Null; Set-Content "$($invented.Folders[0])\playprint-test.exe" 'x' }
    'folders without the uninstall entry' = { New-Item -ItemType Directory $invented.Folders | Out-Null; Set-Link $invented.Links[0] $invented.Target }
    'a shortcut half written' = { [IO.File]::WriteAllText($invented.Links[1], '') }
    'the entry without the folder' = { New-Item -Force $invented.Keys | Out-Null }
    'the startup line alone' = { New-ItemProperty $invented.Lists[0] 'Playprint Test' -Value 'x' | Out-Null }
    'invented data' = { New-Item -ItemType Directory "$out\invente\magasins", "$out\sans-boutique" | Out-Null }
    'the setup that the app started' = { New-Item -ItemType Directory "$out\temporaire\playprint-abc" | Out-Null; Set-Content "$out\temporaire\playprint-abc\Playprint-9.1.0-setup.exe" 'x' }
    'an old journal' = { New-Item -ItemType Directory $out -Force | Out-Null; Set-Content "$out\en-cours.txt" "$PID"; New-Item -ItemType Directory $invented.Folders[1] | Out-Null }
  }
  # Closed, then while a program named like the installed Playprint runs.
  $bad = foreach ($open in $false, $true) {
    if ($open) { $named = & $start "$work\playprint.exe" }
    foreach ($step in $steps.Keys) {
      & $steps[$step]
      $dirty = [bool](Get-Left $invented)
      $first = "$(Invoke-Clean $invented $out)"
      $clean = -not (Get-Left $invented) -and -not (Test-Path "$out\invente") -and -not (Test-Path "$out\sans-boutique") -and -not (Test-Path "$out\temporaire")
      $second = "$(Invoke-Clean $invented $out)"
      if (-not $clean -or $dirty -ne ($first -match '^Nettoyé') -or $second -cne 'Rien ne reste de la version de test.') { "$step, open $open" }
    }
    if ($open) { if ($named.HasExited) { 'it was closed' }; $named | Stop-Process -Force }
  }
  Check 'The cleaning removes what a killed pass left, at every step, then finds nothing' (-not $bad) ($bad -join ' / ')
  $source = Get-Content "$PSScriptRoot\..\pass.ps1" -Raw
  Check 'The pass says to clean when it finds leftovers' ($source -match 'Get-Left \$testPlaces\s+if \(\$left\) \{ return "[^\r\n]*npm run pass -- -Clean')

  # One pass at a time. Two scripts start together, then the winner is killed.
  $lockName = "Global\playprint-pass-$PID"
  $child = ". '$PSScriptRoot\place.ps1'; while (-not (Test-Path '$work\partez')) { Start-Sleep -Milliseconds 5 }; `$lock = Enter-Pass '$lockName'; [bool]`$lock; Start-Sleep 60"
  $code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($child))
  $two = 1, 2 | ForEach-Object { Start-Process powershell.exe '-NoProfile', '-EncodedCommand', $code -NoNewWindow -PassThru -RedirectStandardOutput "$work\verrou$_.txt" -RedirectStandardError "$work\verrou$_-erreurs.txt" }
  Start-Sleep -Milliseconds 1500
  Set-Content "$work\partez" 'x'
  $said = { 1, 2 | ForEach-Object { "$(Get-Content "$work\verrou$_.txt" -ErrorAction SilentlyContinue)" } }
  $clock.Restart(); while ((& $said) -contains '' -and $clock.Elapsed.TotalSeconds -lt 20) { Start-Sleep -Milliseconds 50 }
  Check 'Of two started together, one goes in' (((& $said) | Sort-Object) -join ' ' -ceq 'False True') ((& $said) -join ', ')
  Check 'A third is refused meanwhile' (-not (Enter-Pass $lockName))
  $two | Stop-Process -Force
  $two | ForEach-Object { [void]$_.WaitForExit(3000) }
  $lock = Enter-Pass $lockName
  Check 'Killed, it leaves the way free' ([bool]$lock)
  if ($lock) { $lock.Dispose() }
  $order = 'Enter-Pass', 'if ($Clean)', '$obstacle = Get-Obstacle', '$player = Get-PlayerState', '[Own]::Begin()' | ForEach-Object { $source.IndexOf($_) }
  Check 'The pass and its cleaning take it before anything else' (($order -join ' ') -ceq (($order | Sort-Object) -join ' ') -and $order[0] -gt 0) ($order -join ' ')
  New-Item -ItemType Directory -Force $invented.Folders | Out-Null
  Assert-TestPlaces (Get-TestPlaces)
  $real = Get-TestPlaces
  $player = Get-PlayerPlaces
  Check 'The real places are those of the test identity only' (-not ($real.Folders + $real.Keys | Where-Object { $_ -in $player.App, $player.Entry, $player.Data -or $player.App.StartsWith("$_\") -or $player.Data.StartsWith("$_\") }))

  # Where the test version may be installed by the update from the app.
  Clear-Places $invented
  New-Item -Force "$uninstalls\Playprint" | Out-Null
  $own = @{ App = "$work\local\Playprint\playprint.exe"; Entry = "$uninstalls\Playprint" }
  $say = { param($where) New-ItemProperty $own.Entry UninstallString -Value "`"$where\uninstall.exe`"" -Force | Out-Null }
  & $say "$work\local\Playprint"
  Check 'The free place of the test version is accepted' (-not (Get-SpotRefusal $invented $own))
  $bad = foreach ($step in 'a setup half done', 'the entry without the folder', 'the startup line alone', 'a shortcut half written') {
    & $steps[$step]
    if (-not (Get-SpotRefusal $invented $own)) { $step }
    Clear-Places $invented
  }
  Check 'It is refused when anything of it is already there' (-not $bad) ($bad -join ', ')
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
  Clear-Places $invented
  $commit = 'a' * 40
  $bad = @(($commit, "$commit modified"), ("$commit modified", "$commit modified"), ($commit, ('b' * 40)), ('', '')) | Where-Object { -not (Get-SourceRefusal $_[0] $_[1]) }
  Check 'Setups made from other sources are refused' (-not $bad -and -not (Get-SourceRefusal $commit $commit))

  # The app closes and opens again, as it would be seen.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60, $desk.LastInput())
  function Watch-Invented($moments) { $script:moment = 0; Watch-Replacement 1 { $moments[[Math]::Min($script:moment++, $moments.Count - 1)] } 1 }
  $look = { param($apps, [bool]$setup) @{ Apps = @($apps); Setup = $setup } }
  $seen = Watch-Invented @((& $look 1), (& $look 1 $true), (& $look @() $true), (& $look 2 $true))
  Check 'A replacement is followed to its end' ($seen.Next -eq 2 -and $seen.Closed -and $seen.Setup -and $seen.Most -eq 1)
  $seen = Watch-Invented @((& $look 1), (& $look @(1, 2) $true), (& $look 2))
  Check 'Two Playprints at once are seen' ($seen.Most -eq 2 -and $seen.Next -eq 2 -and -not $seen.Closed)
  $seen = Watch-Invented @((& $look 1), (& $look @()))
  Check 'One that never comes back is given up' ($seen.Next -eq 0 -and $seen.Closed -and $seen.Seconds -lt 3)
  $desk.PersonIn(200)
  Check 'Someone who comes meanwhile stops it' (Test-Stopped { Watch-Replacement 1 { @{ Apps = @(1); Setup = $false } } 20 })
  [Guard]::Stop()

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

  # Every script can be read, and none asks for what is forbidden.
  $scripts = Get-ChildItem "$PSScriptRoot\.." -Recurse -Filter '*.ps1'
  $wrong = foreach ($one in $scripts) {
    $problems = $null
    [void][Management.Automation.Language.Parser]::ParseFile($one.FullName, [ref]$null, [ref]$problems)
    if ($problems) { "$($one.Name): $($problems[0].Message)" }
  }
  Check 'Every script can be read' (-not $wrong) ($wrong -join ' / ')
  # `validate-setup.ps1` stands alone, and refuses to run where Playprint is.
  $loose = $scripts | Where-Object Name -notin 'test.ps1', 'validate-setup.ps1' | Select-String 'Remove-Item|Stop-Process' | Where-Object Line -match '\*|-c?(like|match) '
  Check 'Nothing is deleted or stopped by a part of its name' (-not $loose) ($loose -join ' / ')
  # What only runs during the pass is at least there: commands, and what the
  # scripts ask of the three classes.
  $pass = @($scripts | Where-Object { $_.Name -in 'pass.ps1', 'harness.ps1', 'setup.ps1' -or ($_.Directory.Name -eq 'pass' -and $_.Name -ne 'test.ps1') })
  $trees = $pass | ForEach-Object { [Management.Automation.Language.Parser]::ParseFile($_.FullName, [ref]$null, [ref]$null) }
  $functions = $trees | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] }, $true) } | ForEach-Object Name
  $commands = $trees | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.CommandAst] }, $true) } | ForEach-Object { $_.GetCommandName() } | Where-Object { $_ } | Sort-Object -Unique
  $unknown = $commands | Where-Object { $_ -notin $functions -and -not (Get-Command $_ -ErrorAction SilentlyContinue) }
  Check 'Every command of the pass exists' (-not $unknown -and -not ('inapp', 'update', 'screens', 'counting', 'window', 'idle' | Where-Object { "Test-$_" -notin $functions })) ($unknown -join ', ')
  $asked = $trees | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.MemberExpressionAst] -and $args[0].Static }, $true) } |
    Where-Object { "$($_.Expression)" -in '[Win]', '[Own]', '[Guard]' } | ForEach-Object { "$($_.Expression)$($_.Member)" } | Sort-Object -Unique
  $unknown = $asked | Where-Object { $type, $member = $_ -split '(?<=\])'; -not ($type.Trim('[]') -as [type]).GetMember($member, 'Public,Static') }
  Check 'Everything asked of Windows exists' ($asked.Count -gt 20 -and -not $unknown) ($unknown -join ', ')
  $picture = New-Object Drawing.Bitmap 400, 300
  $black = [Win]::Brightness($picture)
  $canvas = [Drawing.Graphics]::FromImage($picture); $canvas.Clear([Drawing.Color]::White); $canvas.Dispose()
  Check 'A white flash would be seen' ($black -lt 0.01 -and [Win]::Brightness($picture) -gt 0.99)
  $picture.Dispose()
  Check 'It can tell whether a program is full screen' ([Win]::FullScreen() -is [bool])

  $inputs = @($scripts | Where-Object Name -ne 'test.ps1') + @(Get-ChildItem "$PSScriptRoot\.." -Recurse -Filter '*.cs' | Where-Object Name -ne 'guard.cs') | Select-String 'mouse_event|keybd_event|SendInput|SendKeys|\.Press\('
  Check 'Every press goes through the hand that a stop releases' (-not $inputs) ($inputs -join ' / ')
  $forbidden = 'Clipboard|LockWorkStation|SetSuspendState|ChangeDisplaySettings|AppsUseLightTheme|SystemUsesLightTheme|Stop-Computer|Restart-Computer'
  $sources = @($scripts | Where-Object { $_.Name -ne 'test.ps1' -and ($_.Name -in 'pass.ps1', 'harness.ps1', 'setup.ps1' -or $_.Directory.Name -eq 'pass') }) + @(Get-ChildItem "$PSScriptRoot\.." -Recurse -Filter '*.cs')
  Check 'No clipboard, lock, sleep, screen or Windows theme' (-not ($sources | Select-String $forbidden))
} finally {
  [Guard]::Stop()
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
  if (Test-Path $registry) { Remove-Item -Recurse -Force $registry }
}
"`n$failures failure(s)"
exit $failures
