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
function Test-Stopped([scriptblock]$action) { try { [void](& $action); $false } catch { "$_" -match 'STOPPED' } }
$work = New-Item -ItemType Directory "$env:TEMP\playprint-pass-$PID"
$registry = "HKCU:\Software\playprint-pass-$PID"

try {
  # A person, while the script waits for something long.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60)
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
  [Guard]::Start($desk, 60)
  $desk.PersonIn(100)
  Start-Sleep -Milliseconds 1500
  Check 'It also stops when the script is busy elsewhere' ($desk.Left -eq 1 -and $desk.LeftAfter -lt 1000) "$($desk.LeftAfter) ms"
  [Guard]::Stop()

  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60)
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
  [Guard]::Start($desk, 1)
  Check 'It stops when it takes too long' ((Test-Stopped { [Guard]::Rest(5000) }) -and [Guard]::Reason -match 'longer')
  [Guard]::Stop()
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60)
  $desk.Silent = $true
  Check 'It stops when Windows no longer answers' (Test-Stopped { [Guard]::Rest(5000) })
  [Guard]::Stop()

  # Two inputs at once: ours, and somebody's during that very gesture.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60)
  Check 'Someone during its own click is seen' ((Test-Stopped { [Guard]::Do({ $desk.Input(); $desk.Person() }); [Guard]::Rest(100) }) -and $desk.Left -eq 1)
  [Guard]::Stop()
  # Between the last look and the start of a program.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60)
  $script:started = 0
  $first = [Guard]::Run({ $script:started++; 'one' })
  $desk.Person()
  Check 'Nothing starts once someone is there' ($first -eq 'one' -and (Test-Stopped { [Guard]::Run({ $script:started++ }) }) -and $started -eq 1)
  [Guard]::Stop()
  Check 'Not even later' ((Test-Stopped { [Guard]::Run({ $script:started++ }) }) -and $started -eq 1)
  # Something that is not ours: the same stop as for a person.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60)
  Check 'A stop asked by the pass itself is one for good' ((Test-Stopped { [Guard]::Halt('a stranger.') }) -and [Guard]::Reason -ceq 'a stranger.' -and $desk.Left -eq 1 -and (Test-Stopped { [Guard]::Check() }))
  [Guard]::Stop()

  # Whatever is pressed when someone comes is released. No real input: an
  # invented hand notes what would be sent.
  $gestures = [ordered]@{
    'start of a drag' = @({ [Win]::Drag(10, 10, 50, 50) }, 1, 60)
    'middle of a drag' = @({ [Win]::Drag(10, 10, 50, 50) }, 1, 300)
  }
  $bad = foreach ($name in $gestures.Keys) {
    $desk = New-Object FakeDesk
    $desk.Closes = $true
    $hand = New-Object FakeHand $desk
    $hand.At = $gestures[$name][1]; $hand.After = $gestures[$name][2]
    [Hand]::One = $hand
    [Guard]::Start($desk, 60)
    $stopped = Test-Stopped $gestures[$name][0]
    $limit = [Diagnostics.Stopwatch]::StartNew(); while ($desk.Left -eq 0 -and $limit.ElapsedMilliseconds -lt 2000) { Start-Sleep -Milliseconds 5 }
    [Guard]::Stop()
    if (-not $stopped -or $hand.Held) { "$name (stopped $stopped, held $($hand.Held))" }
  }
  Check 'A button held when someone comes is released' (-not $bad) ($bad -join ', ')
  # Without anyone, each is released once and nothing is left to release.
  $desk = New-Object FakeDesk
  $hand = New-Object FakeHand $desk
  [Hand]::One = $hand
  [Guard]::Start($desk, 60)
  [Win]::Click(10, 10, $true); [Win]::Click(10, 10, $false)
  $sent = $desk.Sent
  [Hand]::Release()
  Check 'A click is one call: killed at any moment, nothing stays held' ($hand.Held -eq 0 -and $hand.Taps -eq 2 -and $hand.Presses -eq 0 -and $desk.Sent -eq $sent)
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
  $named = { param($places) $desk = New-Object FakeDesk; $script:desk = $desk; [Own]::Places = $places; [Guard]::Start($desk, 60); try { [Own]::Named($strange) } finally { [Guard]::Stop() } }
  Check 'A program that the pass did not start stops it, even at the right place' ((Test-Stopped { & $named @("$work\$strange.exe") }) -and [Guard]::Reason -match $strange -and $desk.Left -eq 1)
  [void][Own]::Close()
  $alive = Get-Process -Id $outsider -ErrorAction SilentlyContinue
  Check 'That program is not touched' ([bool]$alive)
  if ($alive) { $alive | Stop-Process -Force; [void]$alive.WaitForExit(3000) }
  $mine = & $start "$work\ici\$strange.exe"
  Check 'One of ours is recognised by the job and its path' ("$(& $named @("$work\ici\$strange.exe"))" -eq $mine.Id -and "$(& $named @("$work\ICI\"))" -eq $mine.Id)
  Check 'One of ours at another place stops the pass' ((Test-Stopped { & $named @("$work\ailleurs\$strange.exe") }) -and [Guard]::Reason -match $strange)
  Check 'A place is a whole one, not the beginning of its name' (Test-Stopped { & $named @("$work\ic") })
  $mine | Stop-Process -Force; [void]$mine.WaitForExit(3000)
  Check 'One that has just ended is nobody' (-not (& $named @("$work\ici\")))
  # The window of someone else is neither captured nor pressed. The desktop of
  # Windows stands for it. Nothing here could disturb anyone, even if a check were
  # missing: so bringing to the front is not tried, only read.
  $desk = New-Object FakeDesk; $hand = New-Object FakeHand $desk; [Hand]::One = $hand
  $other = [Win]::Desktop()
  $bad = foreach ($what in { [Own]::Holds($other) }, { [Win]::Shot($other, "$work\autre.png") }, { [Win]::Click(10, 10, $false) }, { [Win]::DoubleClick(10, 10) }, { [Win]::Drag(10, 10, 5, 5) }) {
    [Guard]::Start($desk, 60)
    if (-not (Test-Stopped $what)) { "$what" }
    [Guard]::Stop()
  }
  Check 'The window of another program is neither captured nor pressed' (-not $bad -and $hand.Presses + $hand.Taps -eq 0 -and -not (Test-Path "$work\autre.png")) ($bad -join ', ')
  $focus = [IO.File]::ReadAllText("$PSScriptRoot\..\windows.cs") -split 'public static bool Focus' | Select-Object -Last 1
  Check 'Nor brought to the front: that is asked first' ($focus.IndexOf('if (!Own.Holds(w)) return false;') -gt 0 -and $focus.IndexOf('if (!Own.Holds(w)) return false;') -lt $focus.IndexOf('Own.Bring(w)'))
  # A window of the job that is never shown: this script's own.
  Add-Type -AssemblyName System.Windows.Forms
  $hidden = New-Object Windows.Forms.NativeWindow
  $hidden.CreateHandle((New-Object Windows.Forms.CreateParams))
  $holds = { param($places) [Own]::Places = $places; [Guard]::Start((New-Object FakeDesk), 60); try { [Own]::Holds($hidden.Handle) } finally { [Guard]::Stop() } }
  Check 'A window of ours is, unless its program is at another place' ((& $holds @((Get-Process -Id $PID).Path)) -eq $true -and (Test-Stopped { & $holds @("$work\") }))
  $hidden.DestroyHandle()
  $program = & $start "$work\essai.exe"
  $setup = & $start "$work\essai-setup.exe"
  $stranger = [Own]::Pids().Count
  [Own]::Installing = $true
  $desk = New-Object FakeDesk
  $desk.Closes = $true
  [Guard]::Start($desk, 60)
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
  Check 'Nobody there: it may start' (-not (Get-Refusals 'nobody' $false 120))
  $cases = @(('game', $false, 900), ('launcher', $false, 900), ('unknown', $false, 900), ('', $false, 900), ('Nobody', $false, 900), ('nobody', $true, 900), ('nobody', $false, 119.9), ('nobody', $false, 0))
  Check 'A game, a launcher, a full screen, a recent input or no answer: refused' (-not ($cases | Where-Object { -not (Get-Refusals $_[0] $_[1] $_[2]) }))

  # The installed Playprint, here a windowless program of the same name.
  Copy-Item $ping "$work\playprint.exe"
  $already = Get-PlayerProcesses
  $named = & $start "$work\playprint.exe"
  $seen = Get-PlayerProcesses
  Check 'The installed Playprint is seen when it runs' ($named.Id -in $seen -and $named.Id -notin $already)
  $said = Get-Refusals 'nobody' $false 900 $seen
  Check 'The pass is then refused, in plain words' ($said -match 'Playprint est ouvert.*Quitter')
  $all = @(Get-Refusals 'game' $true 0 $seen)
  Check 'Every reason is said, that one first' ($all.Count -eq 4 -and $all[0] -ceq $said)
  $named | Stop-Process -Force
  [void]$named.WaitForExit(2000)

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

  # The order of the real command, read and not run.
  $source = Get-Content "$PSScriptRoot\..\pass.ps1" -Raw
  function Test-Order([string[]]$steps) { $at = $steps | ForEach-Object { $source.IndexOf($_) }; $at[0] -gt 0 -and ($at -join ' ') -ceq (($at | Sort-Object) -join ' ') }
  Check 'The pass and its cleaning are alone before anything else' (Test-Order '$lock = Enter-Pass', 'if ($Clean) {', '. "$PSScriptRoot\harness.ps1"')
  Check 'It watches, then looks, then writes' (Test-Order '[Guard]::Start($desk,', 'function Get-Obstacles', '$obstacles = @(Get-Obstacles)', 'if ($obstacles) {', 'if ($onlyCheck) {', '[Own]::Begin()', 'New-Pass $base', 'Clear-TestEnvironment', '$env:TEMP = $env:TMP =', 'Reset-Test; & "Test-$current"')
  Check 'The watch ends once the foreground is given back' ((Test-Order '} finally {', '[Own]::GiveBack()', '[Guard]::Stop()', '$settled = Clear-Made') -and $source.IndexOf('[Guard]::Stop()') -eq $source.LastIndexOf('[Guard]::Stop()'))

  # The app closes and opens again, as it would be seen.
  $desk = New-Object FakeDesk
  [Guard]::Start($desk, 60)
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

  # Every script can be read, and none asks for what is forbidden.
  $scripts = Get-ChildItem "$PSScriptRoot\.." -Recurse -Filter '*.ps1'
  $wrong = foreach ($one in $scripts) {
    $problems = $null
    [void][Management.Automation.Language.Parser]::ParseFile($one.FullName, [ref]$null, [ref]$problems)
    if ($problems) { "$($one.Name): $($problems[0].Message)" }
  }
  Check 'Every script can be read' (-not $wrong) ($wrong -join ' / ')
  # `validate-setup.ps1` stands alone, and refuses to run where Playprint is.
  $loose = $scripts | Where-Object Name -notin 'test.ps1', 'test-places.ps1', 'validate-setup.ps1' | Select-String 'Remove-Item|Stop-Process' | Where-Object Line -match '\*|-c?(like|match) '
  Check 'Nothing is deleted or stopped by a part of its name' (-not $loose) ($loose -join ' / ')
  # What only runs during the pass is at least there: commands, and what the
  # scripts ask of the three classes.
  $pass = @($scripts | Where-Object { $_.Name -in 'pass.ps1', 'harness.ps1', 'setup.ps1' -or ($_.Directory.Name -eq 'pass' -and $_.Name -notlike 'test*.ps1') })
  $trees = $pass | ForEach-Object { [Management.Automation.Language.Parser]::ParseFile($_.FullName, [ref]$null, [ref]$null) }
  $functions = $trees | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] }, $true) } | ForEach-Object Name
  $commands = $trees | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.CommandAst] }, $true) } | ForEach-Object { $_.GetCommandName() } | Where-Object { $_ } | Sort-Object -Unique
  $unknown = $commands | Where-Object { $_ -notin $functions -and -not (Get-Command $_ -ErrorAction SilentlyContinue) }
  Check 'Every command of the pass exists' (-not $unknown -and -not ('inapp', 'covers', 'update', 'screens', 'counting', 'window', 'idle' | Where-Object { "Test-$_" -notin $functions })) ($unknown -join ', ')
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

  # Everything the command can reach before `-Check` stops it: nothing there may
  # write, delete, start or stop.
  $entry = [Management.Automation.Language.Parser]::ParseFile((Resolve-Path "$PSScriptRoot\..\pass.ps1"), [ref]$null, [ref]$null)
  $bodies = @{}
  foreach ($tree in $trees) { foreach ($one in $tree.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] }, $true)) { $bodies[$one.Name] = $one } }
  $statements = $entry.EndBlock.Statements
  $last = 0..($statements.Count - 1) | Where-Object { "$($statements[$_])" -match '^if \(\$onlyCheck\)' }
  $clean = 0..($statements.Count - 1) | Where-Object { "$($statements[$_])" -match '^if \(\$Clean\)' }
  # Functions are only followed when they are called. The other scripts are loaded:
  # their own first level counts too.
  $flat = { param($list) $list | Where-Object { $_ -isnot [Management.Automation.Language.FunctionDefinitionAst] } }
  $todo = New-Object Collections.Queue
  & $flat ($statements[0..$last] | Where-Object { $_ -ne $statements[$clean] }) | ForEach-Object { $todo.Enqueue($_) }
  foreach ($tree in $trees | Where-Object { $_.Extent.File -notmatch '\\(pass|rehearse|test[^\\]*)\.ps1$' }) { & $flat $tree.EndBlock.Statements | ForEach-Object { $todo.Enqueue($_) } }
  $reached = New-Object Collections.Generic.HashSet[string]
  $writes = @()
  while ($todo.Count) {
    $tree = $todo.Dequeue()
    foreach ($one in $tree.FindAll({ $args[0] -is [Management.Automation.Language.CommandAst] }, $true)) {
      $command = $one.GetCommandName()
      if ($command -and $bodies.ContainsKey($command)) { if ($reached.Add($command)) { $todo.Enqueue($bodies[$command].Body) } }
      elseif ($command -match '^(New-Item|Set-|Remove-|Copy-|Move-|Rename-|Clear-|Add-Content|Out-File|Start-|Stop-|Invoke-)') { $writes += "$one" }
    }
    foreach ($one in $tree.FindAll({ $args[0] -is [Management.Automation.Language.InvokeMemberExpressionAst] }, $true)) {
      if ("$($one.Member)" -match '^(Write|Append|Create|Delete|Move|SetValue|SetAttributes|Kill|Begin|Click|Focus|Drag|Do|RegRename)') { $writes += "$one" }
    }
    foreach ($one in $tree.FindAll({ $args[0] -is [Management.Automation.Language.FileRedirectionAst] }, $true)) { $writes += "$one" }
  }
  Check '-Check cannot reach anything that writes, starts or stops' ($reached.Contains('Get-Taken') -and $reached.Contains('Get-Damaged') -and $reached.Contains('Get-InappObstacles') -and $reached.Contains('Get-Refusals') -and -not $writes) ($writes -join ' / ')
  $both = 0..($statements.Count - 1) | Where-Object { "$($statements[$_])" -match '^if \(\$Check -and \$Clean\)' }
  $alone = 0..($statements.Count - 1) | Where-Object { "$($statements[$_])" -match 'Enter-Pass$|^\. ' } | Select-Object -First 1
  $refused = try { & { $Check = $Clean = $true; & ([scriptblock]::Create("$($statements[$both])")) }; $false } catch { "$_" -match 'one of them' }
  Check '-Check with -Clean is refused before anything' ($refused -and $both -lt $alone)
  # Every start goes through the guard. The rehearsal has no window and no guard.
  $starts = $trees | Where-Object { $_.Extent.File -notmatch 'rehearse' } | ForEach-Object { $_.FindAll({ $args[0] -is [Management.Automation.Language.CommandAst] -and $args[0].GetCommandName() -eq 'Start-Process' }, $true) }
  Check 'Every program starts through the guard' (@($starts).Count -eq 1 -and "$($bodies['Start-Own'])".Contains("[Guard]::Run({ $starts })")) ($starts -join ' / ')
  $default = "$(($entry.ParamBlock.Parameters | Where-Object { "$($_.Name)" -eq '$Block' }).DefaultValue)"
  $online = $pass | Select-String 'PLAYPRINT_TEST_DOWNLOADS|https:|Invoke-WebRequest' | Where-Object Path -notmatch '\\(covers|rehearse)\.ps1$'
  Check 'Nothing of the default pass uses the Internet' ($default -match 'update' -and $default -notmatch 'covers' -and -not $online) ($online -join ' / ')
  # The startup list of Windows is read, and nothing asks the app to write it. The
  # rehearsal only knows the preview page.
  $startup = $scripts | Where-Object { $_.Name -notlike 'test*.ps1' -and $_.Name -ne 'rehearse.ps1' -and ($_.Name -in 'pass.ps1', 'harness.ps1', 'setup.ps1' -or $_.Directory.Name -eq 'pass') } | Select-String '#startup|set_startup|openWithWindows: true|New-ItemProperty(?! -LiteralPath \$place \$markName )|Set-ItemProperty'
  Check 'No block writes a startup entry' (-not $startup) ($startup -join ' / ')
  # A program is looked for by its name only to be refused, or through the job.
  $byName = $scripts | Where-Object { $_.Name -notlike 'test*.ps1' -and ($_.Name -in 'pass.ps1', 'setup.ps1' -or $_.Directory.Name -eq 'pass') } | Select-String 'Get-Process' | Where-Object Line -notmatch 'Get-Process -Id|est déjà ouverte|est ouverte\. Ferme-la|function Get-PlayerProcesses'
  Check 'No program is chosen by its name alone' (-not $byName) ($byName -join ' / ')

  $inputs = @($scripts | Where-Object Name -notlike 'test*.ps1') + @(Get-ChildItem "$PSScriptRoot\.." -Recurse -Filter '*.cs' | Where-Object Name -ne 'guard.cs') | Select-String 'mouse_event|keybd_event|SendInput|SendKeys|\.Press\('
  Check 'Every press goes through the hand that a stop releases' (-not $inputs) ($inputs -join ' / ')
  $forbidden = 'Clipboard|LockWorkStation|SetSuspendState|ChangeDisplaySettings|AppsUseLightTheme|SystemUsesLightTheme|Stop-Computer|Restart-Computer'
  $sources = @($scripts | Where-Object { $_.Name -notlike 'test*.ps1' -and ($_.Name -in 'pass.ps1', 'harness.ps1', 'setup.ps1' -or $_.Directory.Name -eq 'pass') }) + @(Get-ChildItem "$PSScriptRoot\.." -Recurse -Filter '*.cs')
  Check 'No clipboard, lock, sleep, screen or Windows theme' (-not ($sources | Select-String $forbidden))
} finally {
  [Guard]::Stop()
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
  if (Test-Path $registry) { Remove-Item -Recurse -Force $registry }
}
"`n$failures failure(s)"
exit $failures
