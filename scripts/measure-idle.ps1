# Processor and memory use of the "Playprint Test" build at rest, window hidden.
# Ten minutes by default, as the brief asks. The PC stays usable meanwhile.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/measure-idle.ps1
param([int]$Seconds = 600)

$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Hide {
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
}
'@
$app = (Resolve-Path "$PSScriptRoot\..\target\release\playprint-test.exe").Path
$data = "$env:LOCALAPPDATA\fr.playprint.desktop.test"
if (Get-Process playprint-test -ErrorAction SilentlyContinue) { throw 'Playprint Test is already running.' }

# Playprint and every WebView2 process it started.
function Get-Family([int]$root) {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
  $ids = @($root)
  do {
    $count = $ids.Count
    $ids += $all | Where-Object { $_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids } | ForEach-Object ProcessId
  } while ($ids.Count -gt $count)
  Get-Process -Id $ids -ErrorAction SilentlyContinue
}
function Get-Cpu($family) { ($family | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum }

# A new installation measures nothing before the player agrees. This invented
# database of an earlier version makes the test build track from its start.
if (Test-Path $data) { throw "Already there, left as it is: $data" }
[void](New-Item -ItemType Directory $data)
Copy-Item "$PSScriptRoot\..\crates\playprint-core\tests\data\lot-3c.db" "$data\playprint.db"

$process = Start-Process $app -PassThru
try {
  Start-Sleep 5
  $process.Refresh()
  $window = $process.MainWindowHandle
  [void][Hide]::PostMessage($window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  Start-Sleep 10
  if ([Hide]::IsWindowVisible($window)) { throw 'The window is still visible.' }

  $family = Get-Family $process.Id
  $own = $process.TotalProcessorTime.TotalSeconds
  $before = Get-Cpu $family
  $clock = [Diagnostics.Stopwatch]::StartNew()
  Start-Sleep $Seconds
  $elapsed = $clock.Elapsed.TotalSeconds
  $process.Refresh()
  $ownUsed = $process.TotalProcessorTime.TotalSeconds - $own
  $family = Get-Family $process.Id
  $used = (Get-Cpu $family) - $before
  $capacity = $elapsed * [Environment]::ProcessorCount
  'Duration: {0:n0} s, {1} logical processors, {2} processes' -f $elapsed, [Environment]::ProcessorCount, $family.Count
  'CPU: {0:n2} s used in all, {1:n4} % of the whole machine ({2:n2} s by playprint itself)' -f $used, (100 * $used / $capacity), $ownUsed
  'Private memory: {0:n0} MB in all, {1:n0} MB for playprint itself' -f (($family | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB), ($process.PrivateMemorySize64 / 1MB)
  'Working set: {0:n0} MB in all (pages shared between processes are counted several times)' -f (($family | Measure-Object WorkingSet64 -Sum).Sum / 1MB)
} finally {
  if (-not $process.HasExited) { $process | Stop-Process -Force }
  Start-Sleep 2
  if (Test-Path $data) { Remove-Item -Recurse -Force $data }
}
