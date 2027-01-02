# The real mouse on the notification icon, for the two older validations that ask for
# it: `validate-windows.ps1` and `validate-tracking.ps1`. The pass never loads this.
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class Mouse {
  public struct Rect { public int L, T, R, B; }
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern int GetMenuItemCount(IntPtr menu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuString(IntPtr menu, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr w, IntPtr menu, uint i, out Rect r);
  // With a real move too: windows follow it.
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 0, 0, 0, UIntPtr.Zero); }
  public static void Click(int x, int y, bool right) {
    Move(x, y); Thread.Sleep(250);
    mouse_event(right ? 24u : 6u, 0, 0, 0, UIntPtr.Zero);
  }
}
'@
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
    [Mouse]::Move($box.X + $box.Width / 2, $box.Y + $box.Height / 2)
    [Guard]::Rest(500)
  }
  $script:trayText = $icon.Current.Name.Trim()
  [Mouse]::Click($box.X + $box.Width / 2, $box.Y + $box.Height / 2, $true)
  $popup = Wait-For { [Win]::Find($processId, '#32768', $true) } 4
  if (-not $popup) { throw 'No notification menu' }
  $menu = [Win]::SendMessage($popup, 0x1E1, [IntPtr]::Zero, [IntPtr]::Zero)
  $script:menuTexts = @()
  for ($i = 0; $i -lt [Mouse]::GetMenuItemCount($menu); $i++) {
    $text = New-Object Text.StringBuilder 200
    [void][Mouse]::GetMenuString($menu, $i, $text, 200, 0x400)
    $script:menuTexts += "$text"
    if ("$text" -eq $entry) {
      $rect = New-Object 'Mouse+Rect'
      [void][Mouse]::GetMenuItemRect([IntPtr]::Zero, $menu, $i, [ref]$rect)
    }
  }
  if ($shot) { [Win]::Shot($popup, $shot) }
  [Mouse]::Click(($rect.L + $rect.R) / 2, ($rect.T + $rect.B) / 2, $false)
  [Mouse]::Move($mouse.X, $mouse.Y)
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
