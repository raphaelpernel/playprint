# Shared by the real Windows validations: drives the "Playprint Test" build and
# the test window. Dot-source it with $Out and $Port already set.
$ErrorActionPreference = 'Stop'
# Node answers in UTF-8: accents would be lost with the console's own encoding.
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -Path "$PSScriptRoot\guard.cs", "$PSScriptRoot\windows.cs"
[void][Win]::SetProcessDPIAware()

$release = [IO.Path]::GetFullPath("$PSScriptRoot\..\target\release")
$app = "$release\playprint-test.exe"
$game = "$release\playprint-test-window.exe"
. "$PSScriptRoot\pass\place.ps1"
. "$PSScriptRoot\pass\evidence.ps1"
$data = (Get-TestPlaces).Folders[1]
# Invented stores, empty unless a script fills them: the real libraries of this
# PC never enter a validation. Only the test identity reads this variable.
$stores = $null
$windowClass = 'Tauri Window'
$failures = 0
$automation = [System.Windows.Automation.AutomationElement]
$everything = [System.Windows.Automation.Condition]::TrueCondition

# The test builds that run: during a pass its own only, and any other one stops it.
function Get-TestApps {
  if (-not [Own]::Active) { return @(Get-Process playprint-test -ErrorAction SilentlyContinue) }
  @([Own]::Named('playprint-test') | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
}
# Every program and setup starts here: nothing does once someone is there.
function Start-Own([string]$file, [string[]]$options, [hashtable]$more = @{}) {
  if ($options) { $more.ArgumentList = $options }
  $one = [Guard]::Run({ Start-Process $file -PassThru @more })
  $null = $one.Handle
  $one
}
function Check([string]$what, [bool]$ok, [string]$detail = '') {
  if (-not $ok) { $script:failures++ }
  '{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" })
}
function Wait-For([scriptblock]$condition, [int]$seconds = 8) {
  $limit = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $limit) {
    $value = & $condition
    # A zero pointer is an object, which PowerShell would take for true.
    if ($value -is [IntPtr]) { if ($value -ne [IntPtr]::Zero) { return $value } }
    elseif ($value) { return $value }
    [Guard]::Rest(100)
  }
}
# Keeps one window in front. If the player or another program takes the
# foreground, the measure means nothing: stop instead of blaming the app.
function Hold([IntPtr]$target, [double]$seconds) {
  $clock = [Diagnostics.Stopwatch]::StartNew()
  if ([Win]::GetForegroundWindow() -ne $target) { [void][Win]::Focus($target) }
  while ($clock.Elapsed.TotalSeconds -lt $seconds) {
    if ([Win]::GetForegroundWindow() -ne $target) {
      if ([Win]::Owner([Win]::GetForegroundWindow()) -eq $process.Id) { throw 'FAIL: Playprint took the foreground by itself.' }
      $other = (Get-Process -Id ([Win]::Owner([Win]::GetForegroundWindow())) -ErrorAction SilentlyContinue).ProcessName
      throw ('INCONCLUSIVE: another window ({1}) took the foreground after {0:n1} s. Run again without touching the PC.' -f $clock.Elapsed.TotalSeconds, $other)
    }
    [Guard]::Rest(100)
  }
}
function Invoke-Page([string]$expression) {
  [Guard]::Check()
  # Says where a validation was, if it ever stays there.
  if ($Out -and (Test-Path $Out)) { [IO.File]::AppendAllText("$Out\etapes.txt", "$((Get-Date).ToString('HH:mm:ss.fff')) $expression`r`n") }
  $answer = & node "$PSScriptRoot\page.mjs" $Port eval ($expression -replace '"', '\"')
  if ($LASTEXITCODE -eq 3) {
    # Whether Windows still gets an answer from the window tells a stuck app from a stuck page.
    $alive = @(Get-TestApps | ForEach-Object { "window answers: $($_.Responding), threads: $($_.Threads.Count), processor: $([int]$_.TotalProcessorTime.TotalMilliseconds) ms" })
    if ($Out) { try { Save-Evidence "$Out\blocage-$((Get-Date).ToString('HHmmss'))" $data "$expression [$answer]" } catch { } }
    throw "Page: $expression [$answer] [$($alive -join ' / ')]"
  }
  if ($LASTEXITCODE) { throw "Page: $expression [$answer]" }
  $answer | ConvertFrom-Json
}
function Get-Overview { Invoke-Page "window.__TAURI_INTERNALS__.invoke('overview')" }
# Starts the test build, whose page then answers on $Port.
function Start-Build([string]$file, [string[]]$options) {
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = Get-WebviewArguments $Port
  $env:PLAYPRINT_TEST_STORES = $script:stores
  try {
    Start-Own $file $options
  } finally { $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null }
}
function Start-App {
  $process = Start-Build $app
  $script:window = Wait-For { [Win]::Find($process.Id, $windowClass, $true) }
  if (-not $script:window) { throw 'No Playprint window' }
  # A new installation: agree to the tracking, change nothing about Windows' own
  # start. The rest of the first launch is seen in the preview page.
  [void](Wait-For { Invoke-Page "document.querySelector('#nav-games, #first-next') !== null" })
  if (Invoke-Page "document.querySelector('#first-next') !== null") {
    [void](Invoke-Page "window.__TAURI_INTERNALS__.invoke('finish_first_launch', { activate: true, openWithWindows: null, choice: null })")
  }
  # The games screen, where everything the scripts click starts.
  [void](Wait-For { Invoke-Page "document.querySelector('#nav-games') !== null" })
  [void](Invoke-Page "document.querySelector('#nav-games').click()")
  [void](Wait-For { Invoke-Page "document.querySelector('#add') !== null" })
  $process
}
# Any version of the test build, left on the screen it opens.
function Open-App([string]$file, [string[]]$options, [switch]$Hidden) {
  $process = Start-Build $file $options
  if (-not $Hidden) {
    $script:window = Wait-For { [Win]::Find($process.Id, $windowClass, $true) } 15
    if (-not $script:window) { throw 'No Playprint window' }
    # Behind another window, a page may stop drawing.
    [void][Win]::Focus($script:window)
  }
  if (-not (Wait-For { Invoke-Page "document.querySelector('h1') !== null" } 15)) { throw 'The page stayed empty' }
  $process
}
# The page of a game, from the list, then one line of its menu. An ignored game
# is in a folded part of the list.
function Use-GameMenu([int]$id, [string]$item) {
  [void](Invoke-Page "document.querySelector('.menu-button') ?? (document.querySelector('#game-$id') ?? document.querySelector('#ignored-fold')).click()")
  [void](Wait-For { Invoke-Page "(() => { if (document.querySelector('.menu-button')) return true; document.querySelector('#game-$id')?.click(); return false; })()" })
  [void](Invoke-Page "document.querySelector('.menu-button').click()")
  [void](Wait-For { Invoke-Page "document.querySelector('$item') !== null" })
  [void](Invoke-Page "document.querySelector('$item').click()")
}
function Find-Child([string]$class, [string]$name) {
  $root = $automation::RootElement.FindFirst('Children',
    (New-Object System.Windows.Automation.PropertyCondition($automation::ClassNameProperty, $class)))
  if ($root) { $root.FindAll('Descendants', $everything) | Where-Object { $_.Current.Name -match $name } | Select-Object -First 1 }
}
function Find-TrayIcon {
  $icon = Find-Child 'Shell_TrayWnd' 'Playprint Test ·'
  if (-not $icon) { $icon = Find-Child 'TopLevelWindowForOverflowXamlIsland' 'Playprint Test ·' }
  if (-not $icon) {
    $arrow = Find-Child 'Shell_TrayWnd' '(cachées|hidden icons)'
    if (-not $arrow) { return }
    $arrow.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    [Guard]::Rest(900)
    $icon = Find-Child 'TopLevelWindowForOverflowXamlIsland' 'Playprint Test ·'
  }
  $icon
}
# Real right click on the notification icon, then real click on the entry.
function Invoke-TrayMenu([int]$processId, [string]$entry, [string]$shot) {
  $mouse = [System.Windows.Forms.Cursor]::Position
  # A process that was killed leaves its icon until the mouse goes over it. The
  # others then move: only click on the one still there under the mouse.
  $box = $null
  for ($try = 0; $try -lt 8; $try++) {
    $icon = Find-TrayIcon
    if (-not $icon) { throw 'No notification icon' }
    $now = $icon.Current.BoundingRectangle
    if ($box -and $now -eq $box) { break }
    $box = $now
    [Win]::PutCursor($box.X + $box.Width / 2, $box.Y + $box.Height / 2)
    [Guard]::Rest(500)
  }
  $script:trayText = $icon.Current.Name.Trim()
  [Win]::Click($box.X + $box.Width / 2, $box.Y + $box.Height / 2, $true)
  $popup = Wait-For { [Win]::Find($processId, '#32768', $true) } 4
  if (-not $popup) { throw 'No notification menu' }
  $menu = [Win]::SendMessage($popup, 0x1E1, [IntPtr]::Zero, [IntPtr]::Zero)
  $script:menuTexts = @()
  for ($i = 0; $i -lt [Win]::GetMenuItemCount($menu); $i++) {
    $text = New-Object Text.StringBuilder 200
    [void][Win]::GetMenuString($menu, $i, $text, 200, 0x400)
    $script:menuTexts += "$text"
    if ("$text" -eq $entry) {
      $rect = New-Object 'Win+Rect'
      [void][Win]::GetMenuItemRect([IntPtr]::Zero, $menu, $i, [ref]$rect)
    }
  }
  if ($shot) { [Win]::Shot($popup, $shot) }
  [Win]::Click(($rect.L + $rect.R) / 2, ($rect.T + $rect.B) / 2, $false)
  [Win]::PutCursor($mouse.X, $mouse.Y)
  Wait-Settled
}
# An icon behind the arrow opens a panel of Windows' own. When Quitter ends the
# process that owns the menu, Windows gives the foreground back to that panel a
# moment later: a window focused before that would lose it again.
function Wait-Settled {
  $limit = (Get-Date).AddSeconds(4)
  $since = Get-Date
  $front = [Win]::GetForegroundWindow()
  while ((Get-Date) -lt $limit -and ((Get-Date) - $since).TotalMilliseconds -lt 600) {
    [Guard]::Rest(30)
    $now = [Win]::GetForegroundWindow()
    if ($now -ne $front) { $front = $now; $since = Get-Date }
  }
}
# Answers the Windows file picker that Playprint has just opened.
function Submit-FilePicker([string]$file) {
  $dialog = Wait-For { [Win]::Find($process.Id, '#32770', $true) }
  $picker = $automation::FromHandle($dialog)
  $isNameField = New-Object System.Windows.Automation.AndCondition(
    (New-Object System.Windows.Automation.PropertyCondition($automation::AutomationIdProperty, '1148')),
    (New-Object System.Windows.Automation.PropertyCondition($automation::ClassNameProperty, 'Edit')))
  $field = Wait-For { $picker.FindFirst('Descendants', $isNameField) }
  [Guard]::Rest(500)
  [void][Win]::SetText([IntPtr]$field.Current.NativeWindowHandle, 0xC, [IntPtr]::Zero, $file)
  [void][Win]::PostMessage($dialog, 0x111, [IntPtr]1, [IntPtr]::Zero)
}
function Stop-Test {
  Get-Process playprint-test, playprint-test-window -ErrorAction SilentlyContinue | Stop-Process -Force
}
# Fresh data for the test build only. Its identifier gives it its own data
# folder and single-instance lock: the installed app never notices.
function Initialize-Test {
  if (Get-Process playprint-test -ErrorAction SilentlyContinue) { throw 'Playprint Test is already running.' }
  New-Item -ItemType Directory -Force $Out | Out-Null
  $script:Out = (Resolve-Path $Out).Path
  $script:stores = "$($script:Out)\magasins"
  if (Test-There $script:stores) { Remove-Tree $script:stores }
  New-Item -ItemType Directory $script:stores | Out-Null
  Remove-TestData
}
function Remove-TestData {
  if (Test-There $data) { Remove-Tree $data }
}
