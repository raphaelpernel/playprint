# Processor and memory at rest, never shown, for two minutes.

function Test-Idle([int]$seconds = 120) {
  Use-InventedData
  $process = Open-App $app '--hidden' -Hidden
  [Guard]::Rest(8000)
  $family = { @([Own]::Pids() | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Where-Object ProcessName -in 'playprint-test', 'msedgewebview2') }
  $cpu = { ((& $family) | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum }
  $before = & $cpu
  $clock = [Diagnostics.Stopwatch]::StartNew()
  [Guard]::Rest($seconds * 1000)
  $used = (& $cpu) - $before
  $share = 100 * $used / ($clock.Elapsed.TotalSeconds * [Environment]::ProcessorCount)
  $memory = ((& $family) | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
  $hidden = [Win]::Find($process.Id, $windowClass, $true) -eq [IntPtr]::Zero
  Check 'Au repos, fenêtre cachée : moins de 0,5 % du processeur' ($hidden -and $share -lt 0.5) ('{0:n2} s en {1:n0} s, {2:n3} % du PC, {3:n0} Mo' -f $used, $clock.Elapsed.TotalSeconds, $share, $memory)
  Close-App $process
}
