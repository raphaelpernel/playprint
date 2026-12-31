# What a stuck test build leaves to look at, taken before anything is tidied up.
# It only reads: the test data, and the state of the test build's own processes.
Add-Type @"
using System; using System.IO; using System.Runtime.InteropServices;
public static class Dump {
  [DllImport("dbghelp.dll", SetLastError = true)] static extern bool MiniDumpWriteDump(IntPtr process, int id, IntPtr file, int kind, IntPtr a, IntPtr b, IntPtr c);
  public static bool Write(System.Diagnostics.Process one, string path) {
    using (var file = new FileStream(path, FileMode.Create)) // 0x1000: with the times of each thread.
      return MiniDumpWriteDump(one.Handle, one.Id, file.SafeFileHandle.DangerousGetHandle(), 0x1000, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
  }
}
"@
function Save-Evidence([string]$folder, [string]$from, [string]$why) {
  New-Item -ItemType Directory -Force $folder | Out-Null
  $lines = @((Get-Date).ToString('HH:mm:ss.fff'), $why)
  # One that fails does not lose the others.
  try { Get-ChildItem -LiteralPath $from -File | Copy-Item -Destination $folder } catch { $lines += "data: $_" }
  foreach ($one in Get-Process playprint-test -ErrorAction SilentlyContinue) {
    try {
      $lines += "process $($one.Id), window answers: $($one.Responding), started $($one.StartTime.ToString('HH:mm:ss.fff'))"
      $lines += $one.Threads | ForEach-Object { "  thread $($_.Id) $($_.ThreadState) $(if ($_.ThreadState -eq 'Wait') { $_.WaitReason }) $([int]$_.TotalProcessorTime.TotalMilliseconds) ms" }
      $lines += "dump: $([Dump]::Write($one, "$folder\playprint-test-$($one.Id).dmp"))"
    } catch { $lines += "process: $_" }
  }
  [IO.File]::WriteAllLines("$folder\etat.txt", [string[]]$lines)
}
