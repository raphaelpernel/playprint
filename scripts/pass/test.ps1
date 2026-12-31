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

  # Real processes, without a window.
  [Own]::Begin()
  $ping = "$env:SystemRoot\System32\PING.EXE"
  Copy-Item $ping "$work\essai-setup.exe"
  Copy-Item $ping "$work\essai.exe"
  $start = { param($file) $one = Start-Process $file '-n 60 127.0.0.1' -NoNewWindow -PassThru -RedirectStandardOutput "$work\$([guid]::NewGuid()).txt"; $null = $one.Handle; $one }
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
  Check 'The pass asks before it starts' ((Get-Content "$PSScriptRoot\..\pass.ps1" -Raw) -match '(?s)Get-Refusal [^\r\n]*\(Get-PlayerProcesses\).*\$obstacle = Get-Obstacle\s+if \(\$obstacle\)[^\r\n]*exit 2 \}\s+if \(\$onlyCheck\)')

  # Tidying up, in invented places.
  $invented = @{
    Folders = @("$work\local\Playprint Test", "$work\local\fr.playprint.desktop.test")
    Keys = @("$registry\Uninstall\Playprint Test")
    Lists = @("$registry\Run", "$registry\Approved")
    Links = @("$work\menu\Playprint Test.lnk", "$work\bureau\Playprint Test.lnk")
    Target = "$work\local\Playprint Test\playprint-test.exe"
  }
  # Names that only look alike are somebody else's.
  $kept = "$work\local\Playprint", "$work\local\fr.playprint.desktop", "$work\menu", "$work\menu\Dossier", "$work\bureau", "$work\local\Playprint Testing", "$work\local\fr.playprint.desktop.testing"
  $shell = New-Object -ComObject WScript.Shell
  function Set-Link([string]$file, [string]$target) { $link = $shell.CreateShortcut($file); $link.TargetPath = $target; $link.Save() }
  New-Item -ItemType Directory -Force ($invented.Folders + $kept) | Out-Null
  foreach ($folder in $invented.Folders + $kept) { Set-Content "$folder\fichier.txt" 'x' }
  New-Item -Force ($invented.Keys + "$registry\Uninstall\Playprint" + "$registry\Uninstall\Playprint Testing" + $invented.Lists) | Out-Null
  foreach ($value in 'Playprint', 'Playprint Test', 'Playprint Testing') {
    foreach ($list in $invented.Lists) { New-ItemProperty $list $value -Value 'x' | Out-Null }
  }
  $links = "$work\menu\Playprint.lnk", "$work\menu\Playprint Testing.lnk", "$work\menu\Playprint Test 2.lnk", "$work\menu\Dossier\Playprint Test.lnk"
  # Even when they start the test program.
  foreach ($link in $links + $invented.Links[0]) { Set-Link $link $invented.Target }
  # The exact name, for another program.
  Set-Link $invented.Links[1] "$work\local\Playprint Testing\playprint-test.exe"
  Check 'It sees everything that is left' (@(Get-Left $invented).Count -eq 7)
  Clear-Places $invented
  Check 'A shortcut of that name which starts something else stays, and is reported' ((Test-Path $invented.Links[1]) -and "$(Get-Left $invented)" -ceq $invented.Links[1])
  Set-Content $invented.Links[1] 'x'
  Clear-Places $invented
  Check 'So does one that cannot be read' (Test-Path $invented.Links[1])
  Set-Link $invented.Links[1] $invented.Target
  Clear-Places $invented
  Check 'It leaves nothing of the test identity' (-not (Get-Left $invented))
  Check 'It leaves the rest alone' (-not ($kept | Where-Object { -not (Test-Path "$_\fichier.txt") }) -and (Test-Path "$registry\Uninstall\Playprint") -and (Test-Entry $invented.Lists[0] 'Playprint') -and (Test-Entry $invented.Lists[1] 'Playprint') -and -not ($links | Where-Object { -not (Test-Path $_) }))
  Check 'Similar names stay, in the folders, the keys, the startup lists and the shortcuts' ((Test-Path "$registry\Uninstall\Playprint Testing") -and -not ($invented.Lists | Where-Object { -not (Test-Entry $_ 'Playprint Testing') }) -and (Test-Path "$work\menu\Playprint Testing.lnk") -and (Test-Path "$work\local\Playprint Testing\fichier.txt"))
  $refused = try { Clear-Places @{ Folders = @("$work\local\Playprint"); Keys = @(); Lists = @(); Links = @(); Target = $invented.Target }; $false } catch { $true }
  Check 'A place of the installed Playprint is refused' ($refused -and (Test-Path "$work\local\Playprint\fichier.txt"))
  $refused = try { Clear-Places @{ Folders = @(); Keys = @(); Lists = @(); Links = @($links[0]); Target = $invented.Target }; $false } catch { $true }
  Check 'So is its shortcut' ($refused -and (Test-Path $links[0]))
  Assert-TestPlaces (Get-TestPlaces)
  $real = Get-TestPlaces
  $player = Get-PlayerPlaces
  Check 'The real places are those of the test identity only' (-not ($real.Folders + $real.Keys | Where-Object { $_ -in $player.App, $player.Entry, $player.Data -or $player.App.StartsWith("$_\") -or $player.Data.StartsWith("$_\") }))

  # The installed Playprint, before and after.
  $player = @{ App = "$work\local\Playprint\fichier.txt"; Entry = "$registry\Uninstall\Playprint"; Memory = "$registry\Memory"; Lists = $invented.Lists; Links = @("$work\menu"); Data = "$work\local\fr.playprint.desktop\fichier.txt" }
  $before = Get-PlayerState $player @()
  Check 'Nothing moved' (-not (Compare-PlayerState $before (Get-PlayerState $player @())))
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
  Check 'Every command of the pass exists' (-not $unknown -and -not ('update', 'screens', 'counting', 'window', 'idle' | Where-Object { "Test-$_" -notin $functions })) ($unknown -join ', ')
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
