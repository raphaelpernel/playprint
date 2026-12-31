# Every test of the pass, side by side: each part has its own folder, keys and
# processes. Part of `npm test`. No window is opened.
$parts = @('test.ps1', '') , @('test-places.ps1', 'steps'), @('test-places.ps1', 'end'), @('test-places.ps1', 'clean'), @('test-places.ps1', 'rest')
$work = New-Item -ItemType Directory "$env:TEMP\playprint-tests-$PID"
$failed = 0
try {
  $runs = foreach ($one in $parts) {
    $options = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSScriptRoot\$($one[0])`"")
    if ($one[1]) { $options += '-Part', $one[1] }
    $said = "$work\$($one -join '-').txt"
    $run = Start-Process powershell.exe $options -NoNewWindow -PassThru -RedirectStandardOutput $said -RedirectStandardError "$said.erreurs"
    $null = $run.Handle
    @{ Name = "$one"; Said = $said; Run = $run }
  }
  foreach ($one in $runs) {
    $ended = $one.Run.WaitForExit(180000)
    if (-not $ended) { $one.Run | Stop-Process -Force }
    "`n== $($one.Name)"
    Get-Content $one.Said
    # A script that stops on an error says so here, and never says how many failed.
    if (-not $ended -or $one.Run.ExitCode -ne 0 -or -not (Select-String -Path $one.Said -Pattern '^0 failure' -Quiet)) { $failed++; Get-Content "$($one.Said).erreurs" }
  }
} finally { Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue }
"`n$failed part(s) of $($parts.Count) failed"
exit $failed
