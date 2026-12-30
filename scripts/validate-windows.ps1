# Real Windows validation of lot 1, in about a minute.
#
#   npm run app:build:test
#   cargo build --release -p playprint-test-window
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/validate-windows.ps1
#
# Uses the "Playprint Test" build and its own data folder, never the installed
# app. It takes the foreground, the mouse and the clipboard for a moment: leave
# the PC alone meanwhile. Copied text is put back at the end.
param([string]$Out = "$PSScriptRoot\..\.validation", [int]$Port = 9333)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  public struct Rect { public int L, T, R, B; }
  delegate bool Each(IntPtr window, IntPtr state);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr state);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] public static extern IntPtr SetText(IntPtr w, uint m, IntPtr a, string text);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr menu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuString(IntPtr menu, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr w, IntPtr menu, uint i, out Rect r);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint flags);
  public static IntPtr Find(int pid, string name, bool visible) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((w, _) => {
      uint owner; GetWindowThreadProcessId(w, out owner);
      if (owner != pid) return true;
      var s = new StringBuilder(128); GetClassName(w, s, 128);
      if (s.ToString() != name || (visible && !IsWindowVisible(w))) return true;
      found = w; return false;
    }, IntPtr.Zero);
    return found;
  }
  public static uint Owner(IntPtr w) { uint pid; GetWindowThreadProcessId(w, out pid); return pid; }
  // Windows lets a process take the foreground right after a key press.
  public static bool Focus(IntPtr w) {
    keybd_event(0x12, 0, 0, UIntPtr.Zero); keybd_event(0x12, 0, 2, UIntPtr.Zero);
    SetForegroundWindow(w); System.Threading.Thread.Sleep(150);
    return GetForegroundWindow() == w;
  }
  public static void Click(int x, int y, bool right) {
    SetCursorPos(x, y); System.Threading.Thread.Sleep(250);
    mouse_event(right ? 8u : 2u, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(50);
    mouse_event(right ? 16u : 4u, 0, 0, 0, UIntPtr.Zero);
  }
  // Only this window's own pixels, never the rest of the screen.
  public static void Shot(IntPtr w, string file) {
    Rect r; GetWindowRect(w, out r);
    using (var image = new Bitmap(r.R - r.L, r.B - r.T)) {
      using (var g = Graphics.FromImage(image)) {
        IntPtr dc = g.GetHdc(); PrintWindow(w, dc, 2); g.ReleaseHdc(dc);
      }
      image.Save(file, System.Drawing.Imaging.ImageFormat.Png);
    }
  }
}
'@
[void][Win]::SetProcessDPIAware()

$release = (Resolve-Path "$PSScriptRoot\..\target\release").Path
$app = "$release\playprint-test.exe"
$game = "$release\playprint-test-window.exe"
$data = "$env:LOCALAPPDATA\fr.playprint.desktop.test"
$windowClass = 'Tauri Window'
$failures = 0
$automation = [System.Windows.Automation.AutomationElement]
$everything = [System.Windows.Automation.Condition]::TrueCondition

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
    Start-Sleep -Milliseconds 100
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
      throw ('INCONCLUSIVE: another window took the foreground after {0:n1} s. Run again without touching the PC.' -f $clock.Elapsed.TotalSeconds)
    }
    Start-Sleep -Milliseconds 100
  }
}
function Invoke-Page([string]$expression) {
  $answer = & node "$PSScriptRoot\page.mjs" $Port eval ($expression -replace '"', '\"')
  if ($LASTEXITCODE) { throw "Page: $expression" }
  $answer | ConvertFrom-Json
}
function Get-Overview { Invoke-Page "window.__TAURI_INTERNALS__.invoke('overview')" }
function Start-App {
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"
  $process = Start-Process $app -PassThru
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null
  $script:window = Wait-For { [Win]::Find($process.Id, $windowClass, $true) }
  if (-not $script:window) { throw 'No Playprint window' }
  [void](Wait-For { Invoke-Page "document.querySelectorAll('section').length === 4" })
  $process
}
function Find-Child([string]$class, [string]$name) {
  $root = $automation::RootElement.FindFirst('Children',
    (New-Object System.Windows.Automation.PropertyCondition($automation::ClassNameProperty, $class)))
  if ($root) { $root.FindAll('Descendants', $everything) | Where-Object { $_.Current.Name -match $name } | Select-Object -First 1 }
}
# Real right click on the notification icon, then real click on the entry.
function Invoke-TrayMenu([int]$processId, [string]$entry) {
  $icon = Find-Child 'Shell_TrayWnd' 'Playprint Test ·'
  if (-not $icon) {
    $arrow = Find-Child 'Shell_TrayWnd' '(cachées|hidden icons)'
    $arrow.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 900
    $icon = Find-Child 'TopLevelWindowForOverflowXamlIsland' 'Playprint Test ·'
  }
  $script:trayText = $icon.Current.Name.Trim()
  $mouse = [System.Windows.Forms.Cursor]::Position
  $box = $icon.Current.BoundingRectangle
  [Win]::Click($box.X + $box.Width / 2, $box.Y + $box.Height / 2, $true)
  $popup = Wait-For { [Win]::Find($processId, '#32768', $true) } 4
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
  [Win]::Click(($rect.L + $rect.R) / 2, ($rect.T + $rect.B) / 2, $false)
  [void][Win]::SetCursorPos($mouse.X, $mouse.Y)
}
function Stop-Test {
  Get-Process playprint-test, playprint-test-window -ErrorAction SilentlyContinue | Stop-Process -Force
}

if (Get-Process playprint-test -ErrorAction SilentlyContinue) { throw 'Playprint Test is already running.' }
New-Item -ItemType Directory -Force $Out, "$Out\other" | Out-Null
$Out = (Resolve-Path $Out).Path
if (Test-Path $data) { Remove-Item -Recurse -Force $data }
Copy-Item $game "$Out\other\playprint-test-window.exe" -Force
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut("$Out\Jeu de test.lnk")
$shortcut.TargetPath = $game
$shortcut.Save()

try {
  $process = Start-App
  Check 'Playprint is not elevated' (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'))

  # Association through the real Windows file picker.
  [void](Invoke-Page "document.querySelector('form button').click()")
  $dialog = Wait-For { [Win]::Find($process.Id, '#32770', $true) }
  $picker = $automation::FromHandle($dialog)
  $isNameField = New-Object System.Windows.Automation.AndCondition(
    (New-Object System.Windows.Automation.PropertyCondition($automation::AutomationIdProperty, '1148')),
    (New-Object System.Windows.Automation.PropertyCondition($automation::ClassNameProperty, 'Edit')))
  $field = Wait-For { $picker.FindFirst('Descendants', $isNameField) }
  Start-Sleep -Milliseconds 500
  [void][Win]::SetText([IntPtr]$field.Current.NativeWindowHandle, 0xC, [IntPtr]::Zero, $game)
  [void][Win]::PostMessage($dialog, 0x111, [IntPtr]1, [IntPtr]::Zero)
  [void](Wait-For { Invoke-Page "document.querySelector('#name') !== null" })
  [void](Invoke-Page "(() => { const f = document.querySelector('#name'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(f, 'Jeu de test'); f.dispatchEvent(new Event('input', { bubbles: true })); })()")
  & node "$PSScriptRoot\page.mjs" $Port shot "$Out\1-ajouter-un-jeu.png"
  [void](Invoke-Page "document.querySelector('form button.primary').click()")
  $added = Wait-For { (Get-Overview).games | Where-Object name -eq 'Jeu de test' }
  Check 'Association through the file picker' ($added.path -eq $game)

  # The cross hides the window, the shortcut starts the game.
  [void][Win]::PostMessage($window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 500
  Check 'The cross hides the window and keeps the process' (-not [Win]::IsWindowVisible($window) -and -not $process.HasExited)
  Start-Process "$Out\Jeu de test.lnk"
  $gameProcess = Wait-For { Get-Process playprint-test-window -ErrorAction SilentlyContinue }
  $gameWindow = Wait-For { [Win]::Find($gameProcess.Id, 'PlayprintTestWindow', $true) }
  $watch = [Diagnostics.Stopwatch]::StartNew()
  Check 'The game takes the foreground' ([Win]::Focus($gameWindow))
  Hold $gameWindow 18
  $first = $watch.Elapsed.TotalSeconds
  $counted = (Get-Overview).totalMs / 1000
  Check 'Counts while the window is hidden' ([Math]::Abs($counted - $first) -le 4 -and -not [Win]::IsWindowVisible($window)) ("{0:n1} s played, {1:n1} s counted" -f $first, $counted)

  # Another program with the same file name, in another folder.
  $other = Start-Process "$Out\other\playprint-test-window.exe" -PassThru
  $otherWindow = Wait-For { [Win]::Find($other.Id, 'PlayprintTestWindow', $true) }
  Hold $otherWindow 3
  $paused = Get-Overview
  Hold $otherWindow 5
  $still = Get-Overview
  Check 'Focus change suspends the count' ($paused.status.suspended -eq 'Jeu de test' -and $still.totalMs -eq $paused.totalMs)
  Check 'Same file name in another folder does not count' ($still.recent.Count -eq 1)
  $watch.Restart()
  Hold $gameWindow 16
  $played = $first + $watch.Elapsed.TotalSeconds
  $back = Get-Overview
  Check 'Coming back continues the same session' ($back.recent.Count -eq 1 -and $back.status.kind -eq 'inGame' -and [Math]::Abs($back.totalMs / 1000 - $played) -le 6) ("{0:n1} s played, {1:n1} s counted" -f $played, ($back.totalMs / 1000))

  # A second launch shows the same window.
  Start-Process $app
  Check 'A second launch shows the existing window' ([bool](Wait-For { [Win]::IsWindowVisible($window) }))
  Start-Sleep -Milliseconds 1500
  $running = @(Get-Process playprint-test)
  Check 'Only one process remains' ($running.Count -eq 1 -and $running[0].Id -eq $process.Id)
  Start-Sleep 2
  [Win]::Shot($window, "$Out\2-session-en-cours.png")

  # Quit from the real notification menu while the game is still open.
  Hold $gameWindow 4
  Invoke-TrayMenu $process.Id 'Quitter'
  Check 'Quitter ends the process' ($process.WaitForExit(5000)) "icon: $trayText / menu: $($menuTexts -join ', ')"
  Hold $gameWindow 4

  # Back with the game closed: the session is there and did not grow.
  $gameProcess | Stop-Process -Force
  $process = Start-App
  $kept = Get-Overview
  $session = $kept.recent[0]
  Check 'The session is found again after a restart' ($kept.recent.Count -eq 1 -and -not $session.open -and $session.counted -and $kept.totalMs -ge $back.totalMs) ("{0:n1} s" -f ($kept.totalMs / 1000))
  Check 'Nothing was counted after Quitter' ($kept.totalMs -le $back.totalMs + 9000)
  [Win]::Shot($window, "$Out\3-apres-redemarrage.png")

  $files = Get-ChildItem $data -Filter 'playprint.db*'
  $text = ($files | ForEach-Object { $s = [IO.File]::Open($_.FullName, 'Open', 'Read', 'ReadWrite'); $r = New-Object IO.StreamReader($s, [Text.Encoding]::UTF8); $r.ReadToEnd(); $r.Close() }) -join ''
  Check 'No trace of the other program or of a window title' ($text -match 'playprint-test-window' -and $text -notmatch 'validation\\other' -and $text -notmatch 'Fen.{1,2}tre de test')

  # The image, read back as another program would.
  $clipboard = [System.Windows.Forms.Clipboard]::GetDataObject()
  $formats = if ($clipboard) { $clipboard.GetFormats() } else { @() }
  $copiedText = if ([System.Windows.Forms.Clipboard]::ContainsText()) { [System.Windows.Forms.Clipboard]::GetText() }
  if ($formats.Count -and $null -eq $copiedText) {
    Check 'Image copy' $false 'skipped: the clipboard holds something other than text'
  } else {
    [void](Invoke-Page "document.querySelector('section:last-of-type button').click()")
    [void](Wait-For { Invoke-Page "document.querySelector('section:last-of-type .done').textContent !== ''" })
    $image = [System.Windows.Forms.Clipboard]::GetImage()
    Check 'The clipboard holds the image' ($image.Width -eq 1600 -and $image.Height -eq 900) "$($image.Width) x $($image.Height)"
    $image.Save("$Out\4-image-du-presse-papiers.png")
    if ($null -ne $copiedText) { [System.Windows.Forms.Clipboard]::SetText($copiedText) } else { [System.Windows.Forms.Clipboard]::Clear() }
  }
  & node "$PSScriptRoot\page.mjs" $Port shot "$Out\5-image-copiee.png"
  Invoke-TrayMenu $process.Id 'Quitter'
  Check 'Quitter ends the process again' ($process.WaitForExit(5000))
} finally {
  Stop-Test
  Start-Sleep 2
  if (Test-Path $data) { Remove-Item -Recurse -Force $data }
  Remove-Item -Recurse -Force "$Out\other", "$Out\Jeu de test.lnk"
}
"`n$failures failure(s)"
exit $failures
