# The real pages of the installer, gone through by the watcher of `setup:pages`, out of
# sight: `npm run pages:probe`. The programs are those of release/pages.mjs, which install
# nothing. They open on a desktop that nobody sees (hidden.cs); this script presses their
# main button, as the player will. About a minute, and it stops by itself.
#
# What `pages.ps1` reads of a window is only known from here: run it after a change of
# that file, of the pages, or of Tauri. Not part of `npm test`. Messages are never
# opened: Windows plays a sound with each.
#
#   -Keep <folder>   also keeps the pictures
#   -Record          writes what each page holds in real-pages.json, for test-pages.ps1
param([string]$Keep, [switch]$Record)
Add-Type -ReferencedAssemblies System.Drawing -Path "$PSScriptRoot\..\guard.cs", "$PSScriptRoot\..\windows.cs", "$PSScriptRoot\desk.cs", "$PSScriptRoot\fake.cs", "$PSScriptRoot\hidden.cs"
. "$PSScriptRoot\..\harness.ps1"
. "$PSScriptRoot\..\setup.ps1"
. "$PSScriptRoot\try.ps1"
. "$PSScriptRoot\pages.ps1"
$root = [IO.Path]::GetFullPath("$PSScriptRoot\..\..")
$registry = "HKCU:\Software\playprint-pages-$([guid]::NewGuid().ToString('N'))"
# As long as those of a pass.
$Out = New-Pass "$root\.validation\probe"
$report = "$Out\rapport.txt"
$current = 'pages'; $folders = @{ pages = 'pages' }
$data = "$Out\donnees"
$entry = "$registry\uninstall\Playprint Test"
$tryOld = "$Out\sonde\pages-9.0.0.exe"; $tryNew = "$Out\sonde\pages-9.1.0.exe"
# How long a page stays before its button is pressed.
$dwell = 1200
$dumps = [ordered]@{}

function Write-Line([string]$text) { $text | Out-Host; [IO.File]::AppendAllText($report, "$text`r`n") }
function New-Own([string]$name) { $folder = "$Out\$name-$((++$script:made))"; New-Item -ItemType Directory $folder | Out-Null; $folder }
function Get-SourceRefusal { }
function Get-TestApps { }
function Start-Own([string]$file, [string[]]$options) {
  $script:since = @{}
  [Guard]::Run({ [Hidden]::Start($file, $options -join ' ') })
}
# What a part would have changed once its window is gone: the programs write nothing.
$showWizard = ${function:Show-Wizard}
function Show-Wizard([string]$called, [string]$file, [string[]]$options, [string[]]$expected) {
  & $showWizard $called $file $options $expected
  if ($called -eq 'desinstallation') { [IO.File]::Delete($installed); Remove-Item -LiteralPath $entry; return }
  $version = if ($called -eq 'installation') { '9.0.0' } else { '9.1.0' }
  [IO.File]::WriteAllText($installed, 'x')
  Copy-Item "$Out\sonde\uninstall-$version.exe" "$install\uninstall.exe"
  if (-not (Test-Path $entry)) { New-Item -Force $entry | Out-Null }
  Set-ItemProperty $entry DisplayVersion $version
  Set-ItemProperty $entry UninstallString "`"$install\uninstall.exe`""
}
# The player: each page stays a moment, then its main button. Once, they also go back
# from the page of the folder; once, they type another folder there and put it back.
$typed = 'C:\Ailleurs'
function Set-Folder([IntPtr]$window, [string]$text) {
  $field = [Win]::Controls($window) | Where-Object Id -eq 1019
  [void][Win]::SetText($field.Window, 0xC, [IntPtr]::Zero, $text)
}
$readControls = ${function:Read-Controls}
function Read-Controls([IntPtr]$window) {
  $controls = @(& $readControls $window)
  $kind = Get-PageKind $controls
  if (-not $kind) { return $controls }
  $page = "$part-$kind"
  if (-not $since[$page]) {
    $since[$page] = [Diagnostics.Stopwatch]::StartNew()
    $frame = ($controls | Where-Object { $_.Id -eq 1034 }).Place
    $dumps[$page] = @($controls | ForEach-Object {
        $text = $_.Text.Replace($install, '<dossier>') -replace '(Espace \w+ : ).*', '${1}1.0 Go'
        [ordered]@{ id = $_.Id; class = $_.Class; kind = $_.Kind; text = $text; checked = $_.Checked; shown = $_.Shown; top = $_.Place.T - $frame.T; bottom = $_.Place.B - $frame.T }
      })
  } elseif ($since[$page].ElapsedMilliseconds -gt $dwell) {
    $button = 1
    if ($page -eq 'installation-dossier' -and $steps -notcontains 'back') { $script:steps += 'back'; $button = 3 }
    if ($page -eq 'par-dessus-dossier' -and $steps -notcontains 'typed') { $script:steps += 'typed'; Set-Folder $window $typed; $button = 0 }
    elseif ($page -eq 'par-dessus-dossier' -and $steps -notcontains 'put back') { $script:steps += 'put back'; Set-Folder $window $install; $button = 0 }
    if ($button) { [void][Hidden]::Press($window, $button) }
    $since[$page].Restart()
  }
  $controls
}
# An edge that was never painted, in a picture that was kept.
function Test-BlackEdge([string]$file) {
  $image = [Drawing.Bitmap]::FromFile($file)
  try {
    $middle = [int]($image.Height * 0.95)
    foreach ($x in 0, ($image.Width - 1)) { if (($image.GetPixel($x, $middle).ToArgb() -band 0xFFFFFF) -eq 0) { return $true } }
    ($image.GetPixel([int]($image.Width / 2), $image.Height - 1).ToArgb() -band 0xFFFFFF) -eq 0
  } finally { $image.Dispose() }
}

$made = 0; $tryFailed = ''; $tryDone = $false; $why = ''; $since = @{}; $steps = @(); $part = ''; $bad = @('it did not start')
try {
  # Refused if it is there, and marked: only this run removes it.
  Add-Place $Out $registry
  & node "$root\release\pages.mjs" "$Out\sonde" "$($registry.Substring(6))" | Out-Null
  if ($LASTEXITCODE) { throw 'The pages could not be made.' }
  $install = New-Own 'programme'; $installed = "$install\playprint-test.exe"
  $env:PLAYPRINT_TEST_FOLDER = $install
  $env:TEMP = $env:TMP = New-Own 'temporaire'
  Add-Place $Out $data
  New-Item -ItemType Directory "$Out\pages" | Out-Null
  [Own]::Begin()
  [Own]::Places = @("$Out\")
  [Hidden]::Enter()
  $desk = New-Object FakeTry; $desk.Open()
  [Guard]::Start($desk, 90)
  try { Test-Pages } catch { $why = "$_" } finally { [void][Own]::Close(); [Guard]::Stop(); $desk.Close(); [Hidden]::Leave() }
  if ([Guard]::Reason) { $why = [Guard]::Reason }
  $said = Get-Verdict $tryFailed $tryDone $why 'des pages'
  Write-Line "`r`nPAGES : $said"
  $pictures = @(Get-ChildItem "$Out\pages" -Filter *.png | Sort-Object Name)
  $about = @($notes | Where-Object { $_ -like "Le dossier écrit*« $install »*« $typed »*" })
  $bad = @(
    if ($said -cne 'Réussi') { $said }
    if ($pictures.Count -ne 11) { "$($pictures.Count) pictures, not 11" }
    $pictures | Where-Object { Test-BlackEdge $_.FullName } | ForEach-Object { "a black edge: $($_.Name)" }
    if ($about.Count -ne 1 -or $notes.Count -ne 1) { "the folder that was typed, and nothing else, must be in the notes: $($notes -join ' / ')" }
    if ($steps.Count -ne 3) { "the player did not do everything: $($steps -join ', ')" }
    if ([Hidden]::Seen -or [Hidden]::Looks -lt 100) { "seen $([Hidden]::Seen) time(s) on the desktop of the player, in $([Hidden]::Looks) looks" }
  )
  if ($Keep) {
    New-Item -ItemType Directory -Force $Keep | Out-Null
    $pictures | ForEach-Object { Copy-Item $_.FullName "$Keep\4e-probe-$($_.Name)" }
  }
  if ($Record -and -not $bad) {
    $lines = foreach ($page in $dumps.Keys) { "  `"$page`": [`n$(($dumps[$page] | ForEach-Object { "    $($_ | ConvertTo-Json -Compress)" }) -join ",`n")`n  ]" }
    [IO.File]::WriteAllText("$PSScriptRoot\real-pages.json", "{`n$($lines -join ",`n")`n}`n")
  }
  $scale = [Hidden]::Dpi
  "`r`nScale of these pages: $([int]($scale / 96 * 100)) %. $($pictures.Count) pictures, nothing on the desktop of the player in $([Hidden]::Looks) looks."
} finally {
  Remove-Place $Out $registry
  Remove-Tree $Out
}
if ($bad) { "FAIL  $($bad -join "`nFAIL  ")" } else { 'OK    The watcher goes through every real page' }
exit [int][bool]$bad
