# The pages of the installer shown to the player, from the first line to the last, with
# an invented installer: no setup, no click, no window that can be seen, and nothing of
# an installed Playprint is read or written. Part of `npm test`, about a minute.
Add-Type -ReferencedAssemblies System.Drawing -Path "$PSScriptRoot\..\guard.cs", "$PSScriptRoot\..\windows.cs", "$PSScriptRoot\desk.cs", "$PSScriptRoot\fake.cs"
. "$PSScriptRoot\..\harness.ps1"
. "$PSScriptRoot\..\setup.ps1"
. "$PSScriptRoot\try.ps1"
. "$PSScriptRoot\pages.ps1"
$work = New-Item -ItemType Directory "$env:TEMP\playprint-pages-$PID"
$registry = "HKCU:\Software\playprint-pages-$PID"
$Out = "$work\passage"; $current = 'pages'; $folders = @{ pages = 'pages' }
$install = "$Out\programme-1"
$installed = "$install\playprint-test.exe"
$entry = "$registry\Playprint Test"
$data = "$work\donnees"
$tryOld = "$work\9.0.0-setup.exe"; $tryNew = "$work\9.1.0-setup.exe"
New-Item -ItemType Directory $Out, $install | Out-Null
New-Item -Force $entry | Out-Null
$pagesPause = $pagesRest = 1

# A page as Windows would describe it. The places are those of a real one at 150 %.
function New-Control([int]$id, [string]$class, [string]$text, [string]$kind = '', [bool]$checked = $false, [int]$top = 0, [int]$bottom = 0, [bool]$shown = $true) {
  $one = New-Object Win+Control
  $one.Id = $id; $one.Class = $class; $one.Text = $text; $one.Kind = $kind; $one.Checked = $checked; $one.Shown = $shown; $one.Window = [IntPtr]::Zero
  $place = New-Object Win+Rect; $place.T = $top; $place.B = $bottom; $one.Place = $place
  $one
}
function New-Page([string]$kind) {
  $buttons = (New-Control 3 'Button' '< &Précédent' 'button'), (New-Control 1 'Button' '&Suivant >' 'button'), (New-Control 2 'Button' 'Annuler' 'button')
  $buttons
  New-Control 1037 'Static' 'Un titre' '' $false 0 0 ($kind -notin 'bienvenue', 'fin')
  switch ($kind) {
    'bienvenue' { New-Control 1200 'Static' ''; New-Control 1201 'Static' 'Installer Playprint Test'; New-Control 1202 'Static' 'Encore deux étapes.' }
    'deja-installe' { New-Control 1200 'Static' 'Une ancienne version est installée.'; New-Control 1201 'Button' 'Désinstaller l''ancienne version, puis installer' 'choice'; New-Control 1202 'Button' 'Installer par-dessus (conseillé)' 'choice' $true }
    'dossier' { New-Control 1006 'Static' 'Laisse-le tel quel'; New-Control 1020 'Button' 'Dossier' 'frame'; New-Control 1019 'Edit' $install; New-Control 1001 'Button' 'Parcourir' 'button' }
    'progression' { New-Control 1006 'Static' ''; New-Control 1004 'msctls_progress32' '' }
    'fin' { New-Control 1200 'Static' ''; New-Control 1201 'Static' 'C''est prêt'; New-Control 1202 'Static' 'Playprint Test est installé.'; New-Control 1203 'Button' 'Ouvrir Playprint Test maintenant' 'box' $true; New-Control 1204 'Button' 'Ajouter un raccourci sur le bureau' 'box' $true }
    'confirmation' { New-Control 1000 'Edit' "$install\" '' $false 133 163; New-Control 1029 'Static' 'Dossier :'; New-Control 0 'Button' 'Effacer aussi tes heures et tes réglages (définitif)' 'box' $false 250 287 }
  }
}
$usual = @{
  installation = 'bienvenue', 'dossier', 'progression', 'fin'
  'par-dessus' = 'bienvenue', 'deja-installe', 'dossier', 'progression', 'fin'
  desinstallation = 'confirmation', 'progression'
}
# Built once: a page is read at each turn.
$pagesKnown = @{}
function Copy-Page([string]$kind) {
  if (-not $pagesKnown[$kind]) { $pagesKnown[$kind] = @(New-Page $kind) }
  foreach ($one in $pagesKnown[$kind]) { $copy = New-Object Win+Control; $copy.Window = $one.Window; $copy.Id = $one.Id; $copy.Class = $one.Class; $copy.Text = $one.Text; $copy.Kind = $one.Kind; $copy.Checked = $one.Checked; $copy.Shown = $one.Shown; $copy.Place = $one.Place; $copy }
}
# What a part changes once its last page is over.
function Complete-Fake([string]$part) {
  if ($fake.Cancels -eq $part) { return }
  if ($part -eq 'desinstallation') {
    [IO.File]::Delete($installed); Remove-Item -LiteralPath $entry
    if ($fake.Erases) { Remove-Tree $data }
  } else {
    [IO.File]::WriteAllText($installed, 'x')
    Set-ItemProperty $entry DisplayVersion $(if ($part -eq 'installation') { '9.0.0' } else { '9.1.0' })
    Set-ItemProperty $entry UninstallString "`"$install\uninstall.exe`""
  }
  & $fake.Change $part
}

# Everything the course does goes by here, one turn each, as in `test-try.ps1`.
function Step-Fake {
  if (++$fake.Turn -eq $fake.At) { & $fake.Happens; $limit = [Diagnostics.Stopwatch]::StartNew(); while (-not [Guard]::Reason -and $limit.ElapsedMilliseconds -lt 2000) { Start-Sleep -Milliseconds 5 } }
  if ($fake.Turn -gt 3000) { throw 'It waits for something that never comes.' }
}
function Get-SourceRefusal { Step-Fake }
function Start-Own([string]$file, $options) {
  Step-Fake
  [void][Guard]::Run({ $fake.Started++ })
  $fake.Files += "$([IO.Path]::GetFileName($file)) $options"
  $fake.Part = $part
  $list = if ($fake.Course[$part]) { $fake.Course[$part] } else { $usual[$part] }
  # Each page stays for some looks: the time the player takes.
  $fake.Pages = @($list); $fake.Looks = 0
}
function Get-Wizards {
  Step-Fake
  if (-not $fake.Pages) { return }
  if ($fake.Looks -ge $fake.Stay) {
    $fake.Looks = 0
    if ($fake.Pages[0] -eq 'fin' -and $fake.Ticked) { $fake.Opened++ }
    $fake.Pages = @($fake.Pages | Select-Object -Skip 1)
    $fake.Ticked = $fake.Pages -and $fake.Pages[0] -eq 'fin'
    if (-not $fake.Pages) { Complete-Fake $fake.Part; return }
  }
  7
}
function Get-Dialog { Step-Fake; [IntPtr]7 }
function Read-Controls {
  Step-Fake
  $fake.Looks++
  $kind = $fake.Pages[0]
  $page = switch ($kind) {
    'vide' { New-Control 1037 'Static' '' }
    'message' { New-Control 65535 'Static' 'Playprint Test est ouvert.'; New-Control 1 'Button' 'OK' 'button' }
    'parcourir' { New-Control 100 'SysTreeView32' '' }
    default { Copy-Page $kind }
  }
  if ($kind -eq 'fin' -and -not $fake.Ticked) { $page | Where-Object Text -like 'Ouvrir*' | ForEach-Object { $_.Checked = $false } }
  if ($fake.Looks -gt 4 -and $kind -eq 'confirmation' -and $fake.Erases) { $page | Where-Object Kind -eq 'box' | ForEach-Object { $_.Checked = $true } }
  if ($fake.Touch) { & $fake.Touch $kind $page }
  $page
}
function Clear-Box($window, $box) { Step-Fake; if ($box.Text -like 'Ouvrir*' -and -not $fake.Stubborn) { $fake.Ticked = $false } }
function Save-Page($window, [string]$called) { Step-Fake; if ($called -match $fake.Blind) { return $false }; $fake.Pictures += $called; $true }
function Get-TestApps { Step-Fake; if ($fake.Opened) { 'app' } }
function Close-App { Step-Fake; $fake.Opened = 0; $fake.Closed++ }
function Write-Line([string]$text) { Step-Fake; $fake.Said += $text }
function Check([string]$what, [bool]$ok, [string]$detail = '') { if (-not $ok) { $script:failures++ }; '{0}  {1}{2}' -f $(if ($ok) { 'OK  ' } else { 'FAIL' }), $what, $(if ($detail) { " [$detail]" }) | Out-Default }
# Gives the verdict, as `pass.ps1` would write it.
function Invoke-Pages([hashtable]$change = @{}) {
  $script:fake = @{ Turn = 0; At = 0; Happens = { }; Started = 0; Files = @(); Part = ''; Course = @{}; Pages = @(); Looks = 0; Stay = 3; Ticked = $false; Opened = 0; Closed = 0; Stubborn = $false; Erases = $false; Cancels = ''; Blind = '^$'; Touch = $null; Change = { }; Said = @(); Pictures = @() }
  foreach ($one in $change.Keys) { $fake[$one] = $change[$one] }
  if (Test-There $data) { Remove-Tree $data }
  Add-Place $Out $data
  [IO.File]::Delete($installed); if (Test-Path $entry) { Remove-Item -LiteralPath $entry }
  Add-Place $Out $entry
  # Forgets the stop of the time before.
  [Guard].GetField('reason', 'NonPublic, Static').SetValue($null, $null)
  $script:desk = New-Object FakeTry
  $desk.Open()
  [Guard]::Start($desk, 60)
  $why = ''
  try { Test-Pages } catch { $why = "$_" } finally { [Guard]::Stop(); $desk.Close() }
  if ([Guard]::Reason) { $why = [Guard]::Reason }
  Get-Verdict $tryFailed $tryDone $why 'des pages'
}
# Those whose end is another one than written here.
function Test-Ends($cases) {
  foreach ($name in $cases.Keys) { $expected, $change = $cases[$name]; $said = Invoke-Pages $change; if ($said -notmatch $expected) { "${name}: $said" } }
}
# Changes one control of one page.
function Edit-Page([string]$page, [string]$like, [scriptblock]$how) { { param($kind, $controls) if ($kind -eq $page) { $controls | Where-Object Text -like $like | ForEach-Object $how } }.GetNewClosure() }

$failures = 0
try {
  $said = Invoke-Pages
  $turns = $fake.Turn
  Check 'It goes from the first page to the last' ($said -ceq 'Réussi') $said
  $order = '01-installation-bienvenue 02-installation-dossier 03-installation-progression 04-installation-fin 05-par-dessus-bienvenue 06-par-dessus-deja-installe 07-par-dessus-dossier 08-par-dessus-progression 09-par-dessus-fin 10-desinstallation-confirmation 11-desinstallation-progression'
  Check 'One picture of each page, in order' (($fake.Pictures -join ' ') -ceq $order) ($fake.Pictures -join ' ')
  Check 'The setups get no shortcut, and the folder of the pass' (($fake.Files -join '|') -ceq "9.0.0-setup.exe /NS /D=$install|9.1.0-setup.exe /NS /D=$install|uninstall.exe ") ($fake.Files -join '|')
  Check 'The app is not opened by the last page' ($fake.Closed -eq 0)
  Check 'What it reads is said' (@($fake.Said -match '^OK').Count -eq 16 -and -not ($fake.Said -match '^RATÉ')) "$(@($fake.Said -match '^OK').Count)"

  # A stop at every point of the course, whatever it is doing. The last two are the
  # lines written once every page was seen.
  $clock = [Diagnostics.Stopwatch]::StartNew()
  $bad = foreach ($turn in 1..$turns) {
    $said = Invoke-Pages @{ At = $turn; Happens = { $desk.Press([char]3, 'C', $true); $fake.Was = $fake.Started } }
    if ($said -notmatch $(if ($turn -gt $turns - 2) { '^(Réussi$|Pas concluant.*demandé)' } else { '^Pas concluant.*des pages.*demandé' }) -or $fake.Started -ne $fake.Was -or $desk.Left -ne 1 -or $fake.Turn - $turn -gt 6) { "$turn of ${turns}: $said, $($fake.Turn - $turn) turns later" }
  }
  Check "Ctrl+C stops it at each of its $turns points, and nothing starts afterwards" ($turns -gt 120 -and -not $bad) "$(@($bad)[0..3] -join ' / ') $([int]$clock.Elapsed.TotalSeconds) s"
  $bad = foreach ($case in @({ $desk.Said = 'game' }, 'jeu est ouvert'), @({ $desk.Said = 'unknown' }, 'ne dit pas'), @({ $desk.Own = $true }, 'ton Playprint'), @({ $desk.Wide = $true }, 'plein écran'), @({ $desk.Silent = $true }, 'impossible de savoir')) {
    foreach ($turn in 1, [int]($turns / 4), [int]($turns / 2), ($turns - 2)) {
      $said = Invoke-Pages @{ At = $turn; Happens = $case[0] }
      if ($said -notmatch "^Pas concluant.*$($case[1])" -or $desk.Left -ne 1) { "$($case[1]), ${turn}: $said" }
    }
  }
  Check 'So do a game, a full screen, the installed Playprint and no answer' (-not $bad) ($bad -join ' / ')

  # What is wrong on a page is named, and the others are still shown.
  $bad = Test-Ends ([ordered]@{
      'par-dessus is not there' = '^Raté : Déjà installé : « Installer par-dessus »', @{ Touch = Edit-Page 'deja-installe' 'Installer par-dessus*' { $_.Text = 'Autre' } }
      'erase is not there' = '^Raté : La confirmation : « Effacer » n''est pas coché', @{ Touch = Edit-Page 'confirmation' 'Effacer*' { $_.Kind = 'button' } }
      'erase over the folder' = '^Raté : La confirmation : « Effacer » ne touche pas', @{ Touch = Edit-Page 'confirmation' 'Effacer*' { $place = $_.Place; $place.T = 162; $_.Place = $place } }
      'vous' = '^Raté : Bienvenue : Aucun « vous »', @{ Touch = Edit-Page 'bienvenue' 'Encore*' { $_.Text = 'Veuillez fermer Playprint.' } }
      'a verb said to vous' = '^Raté : La fin : Aucun « vous »', @{ Touch = Edit-Page 'fin' 'C''est*' { $_.Text = 'Cliquez ici' } }
      'data lost by installing over' = '^Raté : Installer par-dessus n''efface pas', @{ Change = { if ($args[0] -eq 'par-dessus') { Remove-Tree $data } } }
    })
  Check 'What is wrong on a page is a failure, which is named' (-not $bad) ($bad -join ' / ')
  $said = Invoke-Pages @{ Touch = Edit-Page 'bienvenue' 'Encore*' { $_.Text = 'Veuillez fermer Playprint.' } }
  Check 'And the next pages are still shown' ($said -match '^Raté' -and $fake.Pictures.Count -eq 11) "$($fake.Pictures.Count)"

  # Between two looks, the player may tick, untick and confirm: nobody saw it.
  $bad = Test-Ends ([ordered]@{
      'par-dessus not checked' = '^Pas concluant.*pas vu : Déjà installé : « Installer par-dessus »', @{ Touch = Edit-Page 'deja-installe' 'Installer par-dessus*' { $_.Checked = $false } }
      'erase checked at the first look' = '^Pas concluant.*pas vu : La confirmation : « Effacer »', @{ Touch = Edit-Page 'confirmation' 'Effacer*' { $_.Checked = $true }; Change = { if ($args[0] -eq 'desinstallation') { Remove-Tree $data } } }
      'erase checked between two looks at the same page' = '^Pas concluant.*pas vu : La confirmation : « Effacer »', @{ Touch = { param($kind, $page) if ($kind -eq 'confirmation' -and $fake.Looks -gt 1) { $page | Where-Object Kind -eq 'box' | ForEach-Object { $_.Checked = $true } } }; Change = { if ($args[0] -eq 'desinstallation') { Remove-Tree $data } } }
      'ticked and confirmed after the last look' = '^Pas concluant.*pas vu : ce qui a effacé les données', @{ Change = { if ($args[0] -eq 'desinstallation') { Remove-Tree $data } } }
      'unticked and confirmed after the last look' = '^Pas concluant.*pas vu : pourquoi les données restent', @{ Stay = 8; Touch = { param($kind, $page) if ($kind -eq 'confirmation' -and $fake.Looks -gt 4) { $page | Where-Object Kind -eq 'box' | ForEach-Object { $_.Checked = $true } } } }
    })
  Check 'A box that nobody saw change is neither a failure nor a success' (-not $bad) ($bad -join ' / ')
  $said = Invoke-Pages @{ Change = { if ($args[0] -eq 'desinstallation') { Remove-Tree $data } } }
  Check 'It is said as such, and never as OK nor RATÉ' (@($fake.Said -match '^PAS VU').Count -eq 1 -and -not ($fake.Said -match '^(OK|RATÉ).*données restent') -and -not ($fake.Said -match '^RATÉ')) "$($fake.Said -match '^PAS VU')"

  # Another folder, typed and confirmed between two looks: the setup refuses by itself
  # (release/installer.test.mjs), and here the page had looked right until the end.
  $typed = New-Item -ItemType Directory "$work\tape"; [IO.File]::WriteAllText("$typed\a moi", 'x')
  $said = Invoke-Pages @{ Cancels = 'installation'; Course = @{ installation = 'bienvenue', 'dossier', 'message' } }
  Check 'A folder typed between two looks ends the part, and is not touched' ($said -match '^Pas concluant' -and $fake.Started -eq 1 -and -not (Test-There $installed) -and [IO.File]::Exists("$typed\a moi")) $said

  # A window that goes before its picture.
  $bad = Test-Ends ([ordered]@{
      'the first page' = '^Pas concluant.*image de la page « Bienvenue » manque', @{ Blind = 'installation-bienvenue' }
      'a page in the middle' = '^Pas concluant.*image de la page « Déjà installé » manque', @{ Blind = 'deja-installe' }
      'the progress only' = '^Réussi$', @{ Blind = 'progression' }
    })
  Check 'A picture that could not be taken is never said to be there' (-not $bad) ($bad -join ' / ')
  # A sure failure is worth more than its picture, and than what comes after.
  $wrong = Edit-Page 'bienvenue' 'Encore*' { $_.Text = 'Veuillez fermer Playprint.' }
  $bad = Test-Ends ([ordered]@{
      'vous on a page without a picture' = '^Raté : Bienvenue : Aucun « vous »', @{ Blind = 'installation-bienvenue'; Touch = $wrong }
      'par-dessus that is not there, without a picture' = '^Raté : Déjà installé : « Installer par-dessus »', @{ Blind = 'deja-installe'; Touch = Edit-Page 'deja-installe' 'Installer par-dessus*' { $_.Text = 'Autre' } }
      'data lost, and a page without a picture' = '^Raté : Installer par-dessus n''efface pas', @{ Blind = 'par-dessus-fin'; Change = { if ($args[0] -eq 'par-dessus') { Remove-Tree $data } } }
      'data lost by a part that was left' = '^Raté : Installer par-dessus n''efface pas', @{ Cancels = 'par-dessus'; Course = @{ 'par-dessus' = 'bienvenue', 'fin' }; Touch = { param($kind) if ($fake.Part -eq 'par-dessus' -and (Test-There $data)) { Remove-Tree $data } } }
    })
  Check 'A failure is never lost with a picture' (-not $bad) ($bad -join ' / ')
  $said = Invoke-Pages @{ Blind = 'installation-bienvenue'; Touch = $wrong }
  Check 'And is said once, however many times the picture is tried' (@($fake.Said -match '^RATÉ').Count -eq 1) "$($fake.Said -match '^RATÉ')"
  $said = Invoke-Pages @{ Blind = 'progression' }
  Check 'The report says which ones are missing' (-not ($fake.Said -match 'La progression : image gardée') -and @($fake.Said -match 'La progression.*image manque').Count -eq 3 -and $fake.Pictures.Count -eq 8) "$($fake.Pictures.Count)"

  # "Désinstaller avant", confirmed between two looks. The uninstaller refuses by itself
  # (release/installer.test.mjs): the key of the pass stays, whenever it stops.
  $nested = @{ 'par-dessus' = 'bienvenue', 'deja-installe', 'message', 'deja-installe', 'dossier', 'progression', 'fin' }
  $said = Invoke-Pages @{ Course = $nested }
  Check 'The other choice goes back to its page, and the pages go on' ($said -ceq 'Réussi') $said
  $nested['par-dessus'] = $nested['par-dessus'] -ne 'message'
  $invented = @{ Made = @($data, $entry); Folders = @(); Links = @(); Keys = @($entry); Lists = @() }
  $said = Invoke-Pages @{ Course = $nested; Stay = 6; Touch = { param($kind) if ($kind -eq 'fin' -and $fake.Part -eq 'par-dessus') { $desk.Press([char]3, 'C', $true) } } }
  $was = Get-State $Out $entry
  Check 'Stopped on the last page after that, nothing is left' ($said -match '^Pas concluant.*demandé' -and $fake.Part -eq 'par-dessus' -and $was -eq 'ours' -and (Clear-Made $invented $Out 2) -and -not (Get-Taken $invented)) "$said, $was"

  # What the player does otherwise says nothing of the pages.
  $bad = Test-Ends ([ordered]@{
      'cancelled at 1' = '^Pas concluant.*annulée', @{ Cancels = 'installation'; Course = @{ installation = 'bienvenue', 'dossier' } }
      'cancelled at 2' = '^Pas concluant.*annulée', @{ Cancels = 'par-dessus'; Course = @{ 'par-dessus' = , 'bienvenue' } }
      'cancelled at 3' = '^Pas concluant.*annulée', @{ Cancels = 'desinstallation'; Course = @{ desinstallation = , 'confirmation' } }
      'another folder' = '^Pas concluant.*dossier a changé', @{ Stay = 8; Touch = { param($kind, $page) if ($kind -eq 'dossier' -and $fake.Looks -gt 5) { $page | Where-Object Id -eq 1019 | ForEach-Object { $_.Text = 'C:\Ailleurs' } } } }
      'the list of folders' = '^Pas concluant.*changer le dossier', @{ Course = @{ installation = 'bienvenue', 'dossier', 'parcourir' } }
      'uninstall instead of over' = '^Pas concluant.*pas prévue', @{ Course = @{ 'par-dessus' = 'bienvenue', 'deja-installe', 'confirmation' } }
      'a page that was not seen' = '^Pas concluant.*« Bienvenue ».*trop vite', @{ Course = @{ installation = 'dossier', 'progression', 'fin' } }
    })
  Check 'A part that is left, or another choice, is never a failure' (-not $bad) ($bad -join ' / ')
  $bad = Test-Ends ([ordered]@{
      'a progress too short' = '^Réussi$', @{ Course = @{ installation = 'bienvenue', 'dossier', 'fin' } }
      'empty moments between pages' = '^Réussi$', @{ Course = @{ installation = 'vide', 'bienvenue', 'vide', 'dossier', 'vide', 'progression', 'fin' } }
      'a message' = '^Réussi$', @{ Course = @{ desinstallation = 'message', 'confirmation', 'progression' } }
    })
  Check 'Nor is a moment that was missed' (-not $bad) ($bad -join ' / ')
  $said = Invoke-Pages @{ Erases = $true; Stay = 8 }
  Check 'The box to erase may be tried' ($said -ceq 'Réussi' -and ($fake.Said -match '« Effacer » vu coché') -and -not (Test-There $data)) $said
  $said = Invoke-Pages @{ Stubborn = $true }
  Check 'An app opened by a click that came first is closed' ($said -ceq 'Réussi' -and $fake.Closed -eq 2 -and $fake.Opened -eq 0) "$said, $($fake.Closed)"

  # What is left: the pictures and the report.
  $owned = "$Out\programme-1", "$Out\temporaire-2"
  New-Item -ItemType Directory -Force "$Out\pages", "$Out\temporaire-2\a" | Out-Null
  foreach ($one in "$Out\pages\01.png", "$Out\rapport.txt", "$Out\temporaire-2\a\b") { [IO.File]::WriteAllText($one, 'x') }
  $left = @(Clear-Pages)
  Check 'Only the pictures and the report are left' (-not $left -and ((Get-ChildItem $Out | ForEach-Object Name) -join ' ') -eq 'pages rapport.txt' -and (Test-Path "$Out\pages\01.png")) ((Get-ChildItem $Out | ForEach-Object Name) -join ' ')

  # The controls of a real window, which is never shown.
  Add-Type -Namespace Test -Name Native -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr CreateWindowExW(uint more, string name, string text, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr id, IntPtr program, IntPtr data); [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr w);'
  $zero = [IntPtr]::Zero
  $top = [Test.Native]::CreateWindowExW(0, 'Static', 'essai', 0, 0, 0, 300, 200, $zero, $zero, $zero, $zero)
  $child = 0x40000000
  $null = [Test.Native]::CreateWindowExW(0, 'Button', 'Écrit à côté', $child + 3, 10, 20, 100, 15, $top, [IntPtr]1203, $zero, $zero)
  $null = [Test.Native]::CreateWindowExW(0, 'Button', 'Un choix', $child + 9, 10, 40, 100, 15, $top, [IntPtr]1204, $zero, $zero)
  $null = [Test.Native]::CreateWindowExW(0, 'Button', 'Suivant', $child, 10, 60, 100, 15, $top, [IntPtr]1, $zero, $zero)
  $null = [Win]::SendMessage(([Win]::Controls($top))[0].Window, 0xF1, [IntPtr]1, $zero)
  $read = [Win]::Controls($top)
  $box = $read[0]
  Check 'It reads the boxes, the choices and the words of a window' (($read.Kind -join ' ') -eq 'box choice button' -and $box.Text -ceq 'Écrit à côté' -and $box.Id -eq 1203 -and $box.Checked -and -not $read[1].Checked -and -not $box.Shown -and $box.Place.B - $box.Place.T -eq 15) ($read.Text -join ' ')
  [Win]::Untick($top, $box.Window)
  Check 'It takes a tick away' (-not ([Win]::Controls($top))[0].Checked)
  $file = "$work\image.png"
  $flat = [Test.Native]::CreateWindowExW(0, 'Static', '', 0, 0, 0, 0, 0, $zero, $zero, $zero, $zero)
  Check 'A window without a size has no picture' (-not [Win]::TryShot($flat, $file) -and -not (Test-Path $file))
  [void][Test.Native]::DestroyWindow($flat)
  [void][Test.Native]::DestroyWindow($top)
  Check 'Nor has one that is gone' (-not [Win]::TryShot($top, $file) -and -not (Test-Path $file))
  Check 'A window that is gone has nothing' ([Win]::Controls($top).Count -eq 0)

  # It never clicks. One box loses its tick, by `Untick` and nothing else.
  $text = [IO.File]::ReadAllText("$PSScriptRoot\pages.ps1")
  Check 'It never clicks, nor takes the foreground' ($text -notmatch 'PostMessage|SendMessage|SetText|Focus|Bring|Push-Control|Invoke-App|Invoke-Page' -and [regex]::Matches($text, 'Untick').Count -eq 1)
  # Each installation of a pass tells its setups which folder is theirs.
  $reset = "$([Management.Automation.Language.Parser]::ParseFile((Resolve-Path "$PSScriptRoot\..\pass.ps1"), [ref]$null, [ref]$null).FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq 'Reset-Test' }, $true))"
  & { function Clear-Test { }; function Use-EmptyStores { }; function Add-Place { }; function New-Own([string]$name) { "$Out\$name-7" }; . ([scriptblock]::Create($reset)); Reset-Test }
  Check 'The pass tells its setups the only folder they may use' ($env:PLAYPRINT_TEST_FOLDER -ceq "$Out\programme-7") $env:PLAYPRINT_TEST_FOLDER
  $env:PLAYPRINT_TEST_FOLDER = $null; $install = "$Out\programme-1"; $installed = "$install\playprint-test.exe"
  # What is against a start, asked of the real command with an invented PC.
  $tree = [Management.Automation.Language.Parser]::ParseFile((Resolve-Path "$PSScriptRoot\..\pass.ps1"), [ref]$null, [ref]$null)
  . ([scriptblock]::Create("$($tree.EndBlock.Statements | Where-Object { $_.Name -eq 'Get-Obstacles' })"))
  function Assert-TestSetup { }
  function Get-TryObstacles([switch]$Alone) { if (-not $Alone) { 'asks for the port of the server' } }
  function Get-WebviewRefusal { }
  function Get-Damaged { }
  function Get-Taken { }
  function Get-Process { }
  function Test-Port { 'asked' }
  function Get-Playing { $playing }
  function Get-PlayerProcesses { $players }
  $Try = $false; $Pages = $guided = $true; $blocks = 'pages'; $tools = "$work"; $players = @(); $playing = 'nobody'
  $testPlaces = @{}; $base = "$work"; $game = "$work\absent.exe"
  foreach ($one in $tryOld, $tryNew, "$work\playing.exe") { [IO.File]::WriteAllText($one, 'x') }
  [Guard].GetField('reason', 'NonPublic, Static').SetValue($null, $null)
  $wide = [Win]::FullScreen()
  $quiet = @(Get-Obstacles | Where-Object { -not $wide -or $_ -notmatch 'plein écran' })
  $playing = 'game'; $players = @(1); $busy = @(Get-Obstacles) -join ' '
  [IO.File]::Delete($tryNew); $missing = @(Get-Obstacles) -join ' '
  Check 'A game, his own Playprint or a missing setup is against a start, and nothing else' (-not $quiet -and $busy -match 'Un jeu est ouvert' -and $busy -match 'Ton Playprint est ouvert' -and $missing -match '9\.1\.0-setup') ($quiet -join ' / ')
} finally {
  Remove-Item -Recurse -Force $work
  if (Test-Path $registry) { Remove-Item -Recurse -Force $registry }
}
"`n$failures failure(s)" | Out-Default
exit $failures
