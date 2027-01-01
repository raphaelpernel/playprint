# What the pass makes, deletes and refuses, on invented folders and keys. No
# window, no click, no key, and none of the places of an installed Playprint is
# written. Part of `npm test`.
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
  function Get-Invented([string]$name) {
    New-Item -ItemType Directory -Force "$work\$name\local", "$work\$name\roaming", "$work\$name\menu", "$work\$name\bureau" | Out-Null
    $places = Get-TestPlaces @{ Local = "$work\$name\local"; Roaming = "$work\$name\roaming"; Programs = "$work\$name\menu"; Desktop = "$work\$name\bureau"; Registry = "$registry\$name" }
    New-Item -Force (@($places.Lists) + (Split-Path $places.Keys[0])) | Out-Null
    $places
  }
  $invented = Get-Invented 'un'
  $base = "$work\un\passages"
  $data, $entry, $memory = $invented.Made
  $uninstalls = Split-Path $entry
  $near = "$work\un\local\Playprint", "$work\un\local\fr.playprint.desktop", "$data.vieux", "$work\un\menu", "$base-autre"
  New-Item -ItemType Directory -Force $near | Out-Null
  foreach ($one in $near) { Set-Content "$one\fichier.txt" 'x' }
  New-Item -Force "$uninstalls\Playprint", "$uninstalls\Playprint Testing" | Out-Null
  New-ItemProperty "$uninstalls\Playprint" DisplayVersion -Value '1' | Out-Null
  New-ItemProperty $invented.Lists[0] 'Playprint' -Value 'x' | Out-Null
  Set-Content "$work\un\menu\Playprint.lnk" 'x'
  $neighbours = { -not ($near | Where-Object { -not (Test-Path "$_\fichier.txt") }) -and (Test-Path "$uninstalls\Playprint") -and (Test-Path "$uninstalls\Playprint Testing") -and (Test-Entry $invented.Lists[0] 'Playprint') }

  # A pass as it is in the middle of a block.
  $claim = {
    $script:pass = New-Pass $base
    foreach ($one in $invented.Made) { Add-Place $pass $one }
    New-Item -ItemType Directory "$pass\programme-1", "$data\sous" | Out-Null
    Set-Content "$pass\programme-1\a.txt" 'x'; Set-Content "$data\sous\a.txt" 'x'
    New-Item "$memory\Playprint Test" | Out-Null
  }
  # The test's own tidying up, whoever made it.
  $wipe = {
    foreach ($one in $data, $base) { if (Test-There $one) { Get-ChildItem -LiteralPath $one -Recurse -Force -File | ForEach-Object { $_.IsReadOnly = $false }; Remove-Tree $one } }
    foreach ($one in $entry, $memory) { if (Test-Path $one) { Remove-Item -Recurse -Force $one } }
  }
  $left = { @(Get-Taken $invented) + @(Get-PassFolders $base) }

  # The older validations, in the folder they are given: one that is there is not theirs.
  $harness = [Management.Automation.Language.Parser]::ParseFile((Resolve-Path "$PSScriptRoot\..\harness.ps1"), [ref]$null, [ref]$null)
  $bodies = $harness.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -in 'Initialize-Test', 'Remove-TestData' }, $true)
  $bad = & {
    . ([scriptblock]::Create($bodies -join "`n"))
    function Get-Process { }
    $Out = "$work\sortie"
    foreach ($one in "$Out\magasins", "$Out\other", $data) {
      New-Item -ItemType Directory $one | Out-Null; Set-Content "$one\a moi.txt" 'x'
      try { Initialize-Test 'other'; "accepted: $one" } catch { if ("$_" -notlike "Already there*$one") { "$_" } }
      if (-not (Test-Path "$one\a moi.txt")) { "deleted: $one" }
      if (@(Get-ChildItem $Out).Count + [int](Test-There $data) -ne 1) { "something was made beside $one" }
      Remove-Tree $one
    }
    Initialize-Test 'other'
    if (-not (Test-Path "$Out\magasins")) { 'no invented stores' }
    New-Item -ItemType Directory $data | Out-Null
    Remove-TestData
    if ((Test-There $data) -or (Test-There "$Out\magasins")) { 'what it made is left, and refused the next time' }
  }
  Check 'An older validation refuses a folder that is there, and removes its own' (-not $bad) ($bad -join ' / ')

  & $claim
  Check 'A pass has a new folder of its own, and marks its three places' ((Split-Path $pass -Leaf) -cmatch $passName -and -not (@($pass) + $invented.Made | Where-Object { (Get-State $pass $_) -ne 'ours' }) -and (New-Pass $base) -ne $pass)
  $refused = foreach ($one in @($invented.Made) + $pass) { try { Add-Place $pass $one } catch { $one } }
  Check 'A place that is taken is refused, even by its own pass' ($refused.Count -eq 4)
  # Deeper than the usual limit of Windows, as the cache of a page may be.
  $deep = "\\?\$data" + ("\$('d' * 100)" * 4)
  [void][IO.Directory]::CreateDirectory($deep); [IO.File]::WriteAllText("$deep\fichier.txt", 'x')
  Check 'Its end removes the three places, and nothing of its folder' ((Clear-Made $invented $pass 2) -and -not (Get-Taken $invented) -and (Test-Path "$pass\programme-1\a.txt"))
  $said = @(Invoke-Clean $invented $base 1)
  Check 'The cleaning removes the passes, says it, then finds nothing' ($said.Count -eq 2 -and -not ($said -notmatch '^Enlevé') -and -not (& $left) -and -not (Invoke-Clean $invented $base 1) -and (& $neighbours)) "$said"

  # Killed after each of its steps. What has no mark yet is empty, and stays.
  $steps = [ordered]@{
    'its folder' = @({ $script:pass = New-Pass $base }, 0)
    'its folder without a mark' = @({ New-Item -ItemType Directory "$base\20270101-000000-00000000" -Force | Out-Null }, 1)
    'a place without a mark' = @({ $script:pass = New-Pass $base; New-Item -ItemType Directory $data | Out-Null }, 1)
    'a key without a mark' = @({ $script:pass = New-Pass $base; New-Item $entry | Out-Null }, 1)
    'one place of three' = @({ $script:pass = New-Pass $base; Add-Place $pass $data }, 0)
    'everything' = @({ & $claim }, 0)
    'a deletion half done' = @({ & $claim; Remove-Tree "$data\sous"; Remove-Place $pass $entry }, 0)
    'a cleaning half done' = @({ & $claim; [void](Clear-Made $invented $pass 1); Remove-Tree "$pass\programme-1" }, 0)
  }
  $bad = foreach ($step in $steps.Keys) {
    & $steps[$step][0]
    $said = "$(Invoke-Clean $invented $base 1)"
    $rest = @(& $left)
    if ($rest.Count -ne $steps[$step][1] -or ($rest -and -not $said.Contains($rest[0]))) { "$step [$rest] $said" }
    & $wipe
  }
  Check 'Killed after any step, the cleaning removes what is marked and names the rest' (-not $bad -and (& $neighbours)) ($bad -join ' / ')

  # The same for real, at any moment. Three together, each in places of its own.
  $code = {
    param($scripts, $base, $registry)
    $ErrorActionPreference = 'Stop'
    . "$scripts\place.ps1"
    $places = Get-TestPlaces @{ Local = "$base\local"; Roaming = "$base\roaming"; Programs = "$base\menu"; Desktop = "$base\bureau"; Registry = $registry }
    while ($true) {
      $pass = New-Pass "$base\passages"
      foreach ($one in $places.Made) { Add-Place $pass $one }
      foreach ($i in 1..20) { [IO.File]::WriteAllText("$($places.Made[0])\$i.txt", 'x') }
      if (-not (Clear-Made $places $pass)) { throw 'Not cleared' }
      [IO.File]::AppendAllText("$base\tours", 'x')
    }
  }
  $runs = foreach ($i in 1..3) {
    $places = Get-Invented "tue$i"
    $text = "& { $code } '$PSScriptRoot' '$work\tue$i' '$registry\tue$i'"
    $one = Start-Process powershell.exe '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($text))) -NoNewWindow -PassThru -RedirectStandardOutput "$work\tue$i\sortie.txt" -RedirectStandardError "$work\tue$i\erreurs.txt"
    $null = $one.Handle
    @{ Base = "$work\tue$i"; Places = $places; Process = $one }
  }
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while (($runs | Where-Object { -not (Test-Path "$($_.Base)\tours") }) -and $clock.Elapsed.TotalSeconds -lt 30) { Start-Sleep -Milliseconds 20 }
  $bad = foreach ($one in $runs) {
    Start-Sleep -Milliseconds (Get-Random -Maximum 60)
    if ($one.Process.HasExited) { "$($one.Base): ended by itself" }
    $one.Process | Stop-Process -Force; [void]$one.Process.WaitForExit(3000)
    [void](Invoke-Clean $one.Places "$($one.Base)\passages" 4)
    foreach ($rest in @(Get-Taken $one.Places) + @(Get-PassFolders "$($one.Base)\passages")) {
      # Between a place and its mark: it can only be empty.
      $holds = if (Test-Key $rest) { $key = Get-Item $rest; $key.ValueCount + $key.SubKeyCount } else { @(Get-ChildItem $rest -Force | Where-Object Length -ne 0).Count }
      if ($holds) { "$rest holds $holds" }
    }
  }
  Check 'Killed for real at any moment, nothing with a content is left' (-not $bad) ($bad -join ' / ')

  # What nothing proves to be ours stays whole, and is named.
  $say = { param($text) [IO.File]::WriteAllText("$data\$markName", $text) }
  $soft = [string][char]0xAD # Nothing at all, for a comparison of words.
  $conflicts = [ordered]@{
    'no mark' = { [IO.File]::Delete("$data\$markName") }
    'an empty mark' = { & $say '' }
    'the mark of another pass' = { & $say (Get-MarkText "$base\20270101-000000-00000000" $data) }
    'the mark of another place' = { & $say (Get-MarkText $pass $entry) }
    'other letters' = { & $say (Get-MarkText $pass $data.ToUpper()) }
    'a letter that is not seen' = { & $say (Get-MarkText $pass $data).Replace('desktop', "desk${soft}top") }
    'something after the mark' = { & $say "$(Get-MarkText $pass $data)x" }
  }
  $bad = foreach ($name in $conflicts.Keys) {
    & $claim
    & $conflicts[$name]
    $said = "$(Invoke-Clean $invented $base 1)"
    if (-not (Test-Path "$data\sous\a.txt") -or @(& $left).Count -ne 1 -or -not $said.Contains("fait : $data")) { "$name [$(& $left)] $said" }
    & $wipe
  }
  & $claim
  New-ItemProperty $entry $markName -Value (Get-MarkText $pass $memory) -Force | Out-Null
  $said = "$(Invoke-Clean $invented $base 1)"
  if (-not (Test-Path $entry) -or -not $said.Contains("fait : $entry")) { "a key: $said" }
  & $wipe
  Check 'A place with another mark, to the letter, stays whole and is named' (-not $bad -and (& $neighbours)) ($bad -join ' / ')

  # The folders of a pass: their whole name, and their own journal.
  $alike = foreach ($name in '20270101-000000-00000000.foreign', 'x.20270101-000000-00000000', '20270101-000000-0000000A', '20270101-000000-0000000') { Add-Place "$base\$name" "$base\$name"; "$base\$name" }
  $damaged = foreach ($name in '20270101-000000-11111111', '20270101-000000-22222222') { New-Item -ItemType Directory "$base\$name" | Out-Null; Set-Content "$base\$name\rapport.txt" 'x'; "$base\$name" }
  [IO.File]::WriteAllText("$($damaged[0])\$markName", (Get-MarkText $damaged[1] $damaged[1]))
  $said = @(Invoke-Clean $invented $base 1)
  $wrong = @($alike) + $damaged | Where-Object { $one = $_; -not (Test-Path $one) -or -not ($said | Where-Object { $_.EndsWith(": $one") }) }
  Check 'A folder that only looks like a pass, or whose journal is damaged, stays and is named' (-not $wrong -and $said.Count -eq 6) "$wrong"
  Check 'Damaged journals are an obstacle, each named' ((@(Get-Damaged $base) -join '|') -ceq ($damaged -join '|'))
  & $wipe

  # Not readable is not absent: the journal stays until all it names is settled.
  & $claim
  $open = [IO.File]::Open("$data\$markName", 'Open', 'ReadWrite', 'None')
  $state = Get-State $pass $data
  $said = "$(Invoke-Clean $invented $base 1)"
  $still = (Get-State $pass $pass) -eq 'ours' -and (Test-Path "$pass\programme-1\a.txt")
  $open.Close()
  Check 'A mark that cannot be read keeps the journal' ($state -eq 'unreadable' -and $still -and $said.Contains("nettoyage : $pass"))
  $open = [IO.File]::Open("$data\sous\a.txt", 'Open', 'Read', 'None')
  [void](Invoke-Clean $invented $base 1)
  $still = $still -and (Get-State $pass $data) -eq 'ours' -and (Get-State $pass $pass) -eq 'ours'
  $open.Close()
  Check 'So does a file that is still open' $still
  $open = [IO.File]::Open("$pass\programme-1\a.txt", 'Open', 'Read', 'None')
  [void](Invoke-Clean $invented $base 1)
  $still = (Get-State $pass $pass) -eq 'ours' -and -not (Get-Taken $invented)
  $open.Close()
  Check 'Or one in its own folder' $still
  Check 'The next cleaning ends it' ("$(Invoke-Clean $invented $base 1)" -ceq "Enlevé : $pass" -and -not (& $left))

  # The journal is read again right before it goes.
  & $claim
  $really = ${function:Get-State}
  $script:reads = 0
  function Get-State([string]$one, [string]$place) {
    if ($place -eq $pass -and ++$script:reads -eq 3) { [IO.File]::WriteAllText("$pass\$markName", 'x') }
    & $really $one $place
  }
  [void](Invoke-Clean $invented $base 1)
  ${function:Get-State} = $really
  Check 'A journal that changed meanwhile is not deleted' ($reads -eq 3 -and (Test-Path "$pass\$markName"))
  & $wipe

  # Another name of the same file, and a link, both leading out of the pass.
  $real = "$work\ailleurs"
  New-Item -ItemType Directory $real | Out-Null
  foreach ($one in 'libre', 'protege') { Set-Content "$real\$one.txt" 'x' }
  & $claim
  foreach ($one in $pass, "$data\sous") {
    New-Item -ItemType Junction "$one\lien" -Value $real | Out-Null
    New-Item -ItemType HardLink "$one\libre.txt" -Value "$real\libre.txt" | Out-Null
  }
  New-Item -ItemType HardLink "$pass\protege.txt" -Value "$real\protege.txt" | Out-Null
  Set-ItemProperty "$real\protege.txt" IsReadOnly $true
  $said = "$(Invoke-Clean $invented $base 1)"
  Check 'What a link or another name leads to keeps its content and its attributes' ((Get-ChildItem $real).Count -eq 2 -and (Get-Item "$real\protege.txt").IsReadOnly -and (Get-Content "$real\libre.txt") -eq 'x' -and -not (Get-Taken $invented))
  Check 'A protected file stays, with its pass, and is said' ((Get-State $pass $pass) -eq 'ours' -and @(Get-ChildItem $pass).Count -eq 2 -and $said -match 'Pas encore enlevé')
  Set-ItemProperty "$real\protege.txt" IsReadOnly $false
  & $wipe
  New-Item -ItemType Junction $data -Value $real | Out-Null
  $pass = New-Pass $base
  [IO.File]::WriteAllText("$real\$markName", (Get-MarkText $pass $data))
  $said = "$(Invoke-Clean $invented $base 1)"
  Check 'A link in the place of ours is not ours' ((Test-Path "$real\libre.txt") -and $said.Contains("fait : $data"))
  [IO.Directory]::Delete($data)
  & $wipe

  # Every name of the test version that is taken, each on its own.
  $taken = [ordered]@{}
  foreach ($one in $invented.Folders) { $taken[$one] = { New-Item -ItemType Directory $one | Out-Null } }
  foreach ($one in $invented.Links) { $taken[$one] = { Set-Content $one 'x' } }
  foreach ($one in $invented.Keys) { $taken[$one] = { New-Item $one | Out-Null } }
  foreach ($list in $invented.Lists) { $taken["$list > Playprint Test"] = { New-ItemProperty ($one -replace ' > .*') 'Playprint Test' -Value 'x' | Out-Null } }
  $bad = foreach ($one in @($taken.Keys)) {
    & $taken[$one]
    if ("$(Get-Taken $invented)" -cne $one -or -not "$(Invoke-Clean $invented $base 1)".Contains("fait : $one")) { $one }
    if ($one -match ' > ') { Remove-ItemProperty ($one -replace ' > .*') 'Playprint Test' } else { Remove-Item -Recurse $one }
  }
  Check 'Each name that is taken is an obstacle, and never removed' ($taken.Count -eq 9 -and -not $bad) ($bad -join ', ')

  # Where everything starts from.
  $before = $env:LOCALAPPDATA
  try {
    $bad = foreach ($root in '', 'relatif', '\racine', 'C:', 'C:\', 'C:relatif', '\\serveur\partage', "$work\local\..\local", "$work/local") {
      $env:LOCALAPPDATA = $root
      if (-not $(try { [void](Get-TestPlaces); $false } catch { $true })) { "environment '$root'" }
      $other = $invented.Roots.Clone(); $other.Local = $root
      if (-not $(try { [void](Get-TestPlaces $other); $false } catch { $true })) { "root '$root'" }
      if (-not $(try { Remove-Tree $root; $false } catch { $true })) { "deletion '$root'" }
    }
  } finally { $env:LOCALAPPDATA = $before }
  Check 'An empty, relative or incomplete base is refused' (-not $bad) ($bad -join ', ')
  $places = Get-TestPlaces
  $player = Get-PlayerPlaces
  Check 'The real places are those of the test identity only' ($places.Made.Count -eq 3 -and -not (@($places.Folders) + @($places.Keys) + @($places.Made) | Where-Object { $_ -in $player.App, $player.Entry, $player.Memory, $player.Data -or $player.App.StartsWith("$_\") -or $player.Data.StartsWith("$_\") }))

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
  $code = ". '$PSScriptRoot\place.ps1'; `$ProgressPreference = 'SilentlyContinue'; Clear-TestEnvironment; Get-ChildItem Env: | Where-Object Name -match '^(PLAYPRINT|WEBVIEW2)_|^(HTTP|HTTPS|ALL|NO)_PROXY$' | ForEach-Object { `$_.Name + '=' + `$_.Value }; `$env:Path.Length -gt 0"
  $seen = powershell -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))
  foreach ($one in 'PLAYPRINT_TEST_DOWNLOADS', 'PLAYPRINT_TEST_STORES', 'WEBVIEW2_USER_DATA_FOLDER', 'HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY', 'NO_PROXY') { [Environment]::SetEnvironmentVariable($one, $null) }
  Check 'What the terminal gave is cleared, and this PC is asked without a proxy' (($seen -join ' ') -ceq 'NO_PROXY=127.0.0.1,localhost True') ($seen -join ' ')
  Check 'The page is sent nowhere' ((Get-WebviewArguments 9333) -match '--proxy-server=http://127\.0\.0\.1:9 ' -and (Get-WebviewArguments 9333) -match 'port=9333 ')

  # The installed Playprint, before and after.
  $player = @{ App = "$work\un\local\Playprint\fichier.txt"; Entry = "$uninstalls\Playprint"; Memory = "$registry\Memory"; Lists = $invented.Lists; Links = @("$work\un\menu"); Data = "$work\un\local\fr.playprint.desktop\fichier.txt" }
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
  $command = '"C:\Essai secret\playprint.exe" --hidden'
  Set-ItemProperty $invented.Lists[0] 'Playprint' $command
  $before = Get-PlayerState $player @()
  Set-ItemProperty $invented.Lists[0] 'Playprint' "$command "
  $moved = @(Compare-PlayerState $before (Get-PlayerState $player @()))
  Check 'Another startup command under the same name is reported, and never written' (($moved -join ', ') -eq 'startup command' -and (Write-PlayerState $before) -notmatch 'secret|hidden') ($moved -join ', ')
  $before = Get-PlayerState $player @()
  Set-Content $player.App 'xx'
  Remove-ItemProperty $invented.Lists[0] 'Playprint'
  Remove-Item "$work\un\menu\Playprint.lnk"
  New-Item -Force "$($player.Memory)\Playprint Test" | Out-Null
  $moved = @(Compare-PlayerState $before (Get-PlayerState $player @()))
  Check 'Program, startup entry, setup memory and shortcut are reported' (-not (Compare-Object $moved 'program', 'startup entry', 'startup command', 'setup memory', 'shortcuts')) ($moved -join ', ')
} finally {
  if ($runs) { $runs.Process | Where-Object { -not $_.HasExited } | Stop-Process -Force }
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
  if (Test-Path $registry) { Remove-Item -Recurse -Force $registry }
}
"`n$failures failure(s)"
exit $failures
