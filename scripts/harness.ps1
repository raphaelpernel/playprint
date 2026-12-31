# Shared by the real Windows validations: drives the "Playprint Test" build and
# the test window. Dot-source it with $Out and $Port already set.
$ErrorActionPreference = 'Stop'
# Node answers in UTF-8: accents would be lost with the console's own encoding.
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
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
# Invented stores, empty unless a script fills them: the real libraries of this
# PC never enter a validation. Only the test identity reads this variable.
$stores = $null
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
      $other = (Get-Process -Id ([Win]::Owner([Win]::GetForegroundWindow())) -ErrorAction SilentlyContinue).ProcessName
      throw ('INCONCLUSIVE: another window ({1}) took the foreground after {0:n1} s. Run again without touching the PC.' -f $clock.Elapsed.TotalSeconds, $other)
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
  $env:PLAYPRINT_TEST_STORES = $script:stores
  $process = Start-Process $app -PassThru
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null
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
# Real right click on the notification icon, then real click on the entry.
function Invoke-TrayMenu([int]$processId, [string]$entry, [string]$shot) {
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
  if ($shot) { [Win]::Shot($popup, $shot) }
  [Win]::Click(($rect.L + $rect.R) / 2, ($rect.T + $rect.B) / 2, $false)
  [void][Win]::SetCursorPos($mouse.X, $mouse.Y)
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
    Start-Sleep -Milliseconds 30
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
  Start-Sleep -Milliseconds 500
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
  if (Test-Path $script:stores) { Remove-Item -Recurse -Force $script:stores }
  New-Item -ItemType Directory $script:stores | Out-Null
  Remove-TestData
}
function Remove-TestData {
  if (Test-Path $data) { Remove-Item -Recurse -Force $data }
}
