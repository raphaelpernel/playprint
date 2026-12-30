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

. "$PSScriptRoot\harness.ps1"

Initialize-Test
New-Item -ItemType Directory -Force "$Out\other" | Out-Null
Copy-Item $game "$Out\other\playprint-test-window.exe" -Force
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut("$Out\Jeu de test.lnk")
$shortcut.TargetPath = $game
$shortcut.Save()

try {
  $process = Start-App
  Check 'Playprint is not elevated' (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'))

  # Association through the real Windows file picker.
  [void](Invoke-Page "document.querySelector('#add-file').click()")
  Submit-FilePicker $game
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
    # Not ours to replace. The page draws the image and stops before the copy;
    # the copy itself is tested on a private clipboard by src-tauri/src/clipboard.rs.
    [void](Invoke-Page "(() => { HTMLCanvasElement.prototype.toBlob = function (done) { window.drawn = this.width + ' x ' + this.height; done(null); }; document.querySelector('section:last-of-type button').click(); })()")
    $drawn = Wait-For { Invoke-Page 'window.drawn' }
    Check 'The page draws the image, not copied: the clipboard holds something other than text' ($drawn -eq '1600 x 900') $drawn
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
  Remove-TestData
  Remove-Item -Recurse -Force "$Out\other", "$Out\Jeu de test.lnk"
}
"`n$failures failure(s)"
exit $failures
