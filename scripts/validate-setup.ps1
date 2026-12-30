# Installs, starts and uninstalls the real setup, without its assistant pages,
# and checks that the data survives. Refuses to run if Playprint is already
# installed or has data on this PC, so it can never touch a real history.
#
#   npm run app:build
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/validate-setup.ps1
$ErrorActionPreference = 'Stop'
$setup = (Get-Item "$PSScriptRoot\..\target\release\bundle\nsis\Playprint_*_x64-setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
$install = "$env:LOCALAPPDATA\Playprint"
$data = "$env:LOCALAPPDATA\fr.playprint.desktop"
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Playprint'
$machineEntry = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Playprint'
$startMenu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
# Where the setup remembers its folder and language for a reinstall.
$memory = 'HKCU:\Software\Playprint'
$failures = 0

foreach ($path in $install, $data, $entry, $memory) {
  if (Test-Path $path) { throw "Playprint is already on this PC: $path" }
}
if (Get-Process playprint -ErrorAction SilentlyContinue) { throw 'Playprint is running.' }

function Check([string]$what, [bool]$ok, [string]$detail = '') {
  if (-not $ok) { $script:failures++ }
  '{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" })
}
function Get-Shortcuts { @(Get-ChildItem $startMenu, ([Environment]::GetFolderPath('Desktop')) -Recurse -Filter 'Playprint*.lnk' -ErrorAction SilentlyContinue) }

try {
  $elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
  $bytes = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($setup))
  Check 'Run without administrator rights' (-not $elevated)
  Check 'The setup does not ask for elevation' ($bytes -match 'requestedExecutionLevel level="asInvoker"') "signature: $((Get-AuthenticodeSignature $setup).Status)"
  $run = Start-Process $setup '/S' -PassThru -Wait
  Check 'The setup installs' ($run.ExitCode -eq 0 -and (Test-Path "$install\playprint.exe")) ("setup {0:n1} MB, installed {1:n1} MB" -f ((Get-Item $setup).Length / 1MB), ((Get-ChildItem $install -Recurse | Measure-Object Length -Sum).Sum / 1MB))
  Check 'Installed for this user only' ((Test-Path $entry) -and -not (Test-Path $machineEntry))
  Check 'Nothing but Playprint is installed' (-not (Get-ChildItem $install -Recurse -Filter '*test*'))
  $links = Get-Shortcuts
  Check 'A Start menu shortcut exists' ([bool]($links | Where-Object FullName -like "$startMenu*"))

  $process = Start-Process ($links | Where-Object FullName -like "$startMenu*" | Select-Object -First 1).FullName -PassThru
  Start-Sleep 4
  $running = @(Get-Process playprint -ErrorAction SilentlyContinue)
  Check 'The installed app starts from the Start menu' ($running.Count -eq 1 -and $running[0].Path -eq "$install\playprint.exe" -and $running[0].MainWindowTitle -eq 'Playprint')
  Check 'Data is outside the install folder' (Test-Path "$data\playprint.db")
  $running | Stop-Process -Force
  Start-Sleep 2
  $before = (Get-FileHash "$data\playprint.db").Hash

  # The uninstaller copies itself elsewhere, so wait for its result.
  Start-Process "$install\uninstall.exe" '/S' -Wait
  for ($i = 0; $i -lt 50 -and (Test-Path $install); $i++) { Start-Sleep -Milliseconds 200 }
  Check 'The app is uninstalled' (-not (Test-Path $install) -and -not (Test-Path $entry) -and (Get-Shortcuts).Count -eq 0)
  Check 'The data is preserved' ((Test-Path "$data\playprint.db") -and (Get-FileHash "$data\playprint.db").Hash -eq $before)
} finally {
  # Everything below was created by this run: the guard above made sure of it.
  Get-Process playprint -ErrorAction SilentlyContinue | Where-Object Path -like "$install*" | Stop-Process -Force
  Start-Sleep 1
  if (Test-Path "$install\uninstall.exe") { Start-Process "$install\uninstall.exe" '/S' -Wait; Start-Sleep 3 }
  if (Test-Path $memory) { "INFO  The uninstaller leaves its own registry key [$memory]" }
  foreach ($path in $data, $memory) { if (Test-Path $path) { Remove-Item -Recurse -Force $path } }
}
$left = @($install, $data, $entry, $memory) | Where-Object { Test-Path $_ }
Check 'Nothing is left on this PC' (-not $left) ($left -join ', ')
"`n$failures failure(s)"
exit $failures
