# The setups of the test identity, installed and removed. Dot-source it after
# `harness.ps1`: it writes nowhere but in the places of "Playprint Test".
$name = 'Playprint Test'
$install, $null, $roaming = (Get-TestPlaces).Folders
$uninstall = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
$entry = "HKCU:\$uninstall\$name"
$memory = "HKCU:\Software\$name"
$installed = "$install\playprint-test.exe"
$places = $install, $data, $roaming, $entry, $memory

function Assert-TestSetup([string]$setup) {
  $product = (Get-Item $setup).VersionInfo.ProductName
  if ("$product".Trim() -cne $name) { throw "Not a test setup: $setup [$product]" }
}
function Get-Shortcuts {
  @((Get-TestPlaces).Links | Where-Object { Test-Path -LiteralPath $_ } | Get-Item)
}
# How many times Windows lists it among the installed programs.
function Get-EntryCount { @(Get-ItemProperty "HKCU:\$uninstall\*" | Where-Object DisplayName -ceq $name).Count }
# Without a window. A stop in the middle lets it finish: see guard.cs.
function Invoke-Quietly([string]$file, [string[]]$options) {
  [Own]::Installing = $true
  $run = Start-Own $file $options
  while (-not $run.WaitForExit(50)) { [Guard]::Check() }
  $run.ExitCode
}
function Install-Setup([string]$setup) {
  # No shortcut: nothing could say later that one is ours. The folder goes last.
  $code = Invoke-Quietly $setup @('/S', '/NS', "/D=$install")
  if ($code) { throw "Setup: exit code $code" }
}
# The pages a player sees, answered through messages to their own buttons.
function Find-Control([IntPtr]$dialog, [string]$text) {
  $automation::FromHandle($dialog).FindAll('Descendants', $everything) |
    Where-Object { $_.Current.Name.Replace('&', '') -like $text -and $_.Current.NativeWindowHandle } | Select-Object -First 1
}
function Push-Control([IntPtr]$dialog, [string]$text) {
  $control = Wait-For { Find-Control $dialog $text } 15
  if (-not $control) { throw "Assistant: no '$text'" }
  [void][Win]::PostMessage([IntPtr]$control.Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero)
  [Guard]::Rest(700)
}
function Install-WithPages([string]$setup) {
  [Own]::Installing = $false
  $run = Start-Own $setup '/NS'
  $dialog = Wait-For { [Win]::Find($run.Id, '#32770', $true) } 15
  Push-Control $dialog 'Suivant*'
  $default = Wait-For { Find-Control $dialog 'Installer par-dessus*' }
  Check 'The assistant sees the older version, and installs over it' ($default -and [Win]::SendMessage([IntPtr]$default.Current.NativeWindowHandle, 0xF0, [IntPtr]::Zero, [IntPtr]::Zero) -eq [IntPtr]1)
  [Win]::Shot($dialog, "$Out\assistant-mise-a-jour.png")
  # Each page has one button to go on, and the installation goes on by itself.
  $limit = (Get-Date).AddSeconds(30)
  while (-not (Find-Control $dialog 'Ouvrir*') -and (Get-Date) -lt $limit) {
    $next = Find-Control $dialog 'Installer'
    if (-not $next) { $next = Find-Control $dialog 'Suivant*' }
    if ($next -and $next.Current.IsEnabled) { [void][Win]::PostMessage([IntPtr]$next.Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero) }
    [Guard]::Rest(700)
  }
  # The last page offers to start the app: not here, it would lose its test stores.
  Push-Control $dialog 'Ouvrir*'
  # A click message is ignored while the assistant is not the active window: this
  # is the command its main button (1) sends.
  if (-not (Find-Control $dialog 'Terminer')) { throw "Assistant: no 'Terminer'" }
  [void][Win]::PostMessage($dialog, 0x111, [IntPtr]1, [IntPtr]::Zero)
  if (-not $run.WaitForExit(10000)) {
    [Win]::Shot($dialog, "$Out\assistant-bloque.png")
    $controls = $automation::FromHandle($dialog).FindAll('Descendants', $everything) | ForEach-Object { "$($_.Current.ClassName) [$($_.Current.Name)] $($_.Current.AutomationId) $($_.Current.IsEnabled)" }
    throw "The assistant is still open: $($controls -join '; ')"
  }
}
function Uninstall-App([string[]]$options) {
  [void](Invoke-Quietly "$install\uninstall.exe" $options)
  # The uninstaller goes on from a copy of itself.
  [void](Wait-For { -not (Test-Path $install) -and -not (Test-Path $entry) } 15)
}
function Get-Kept($overview) {
  $games = $overview.games | Sort-Object id | ForEach-Object { "$($_.id)|$($_.name)|$($_.path)|$($_.totalMs)|$($_.sessions)" }
  $sessions = $overview.recent | Sort-Object id | ForEach-Object { "$($_.id)|$($_.game)|$($_.startUtcMs)|$($_.durationMs)" }
  (@($overview.totalMs) + $games + $sessions) -join "`n"
}

