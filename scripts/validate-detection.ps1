# Real Windows validation of lot 2B, with invented stores. Two scenarios of
# less than a minute each; they take the foreground.
#
#   npm run app:build:test
#   cargo build --release -p playprint-test-window
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/validate-detection.ps1 -Scenario stores
#   ... -Scenario open
#
# Uses the "Playprint Test" build and its own data folder. Every game is a copy
# of the test window: no real library, game or launcher is read or started.
param(
  [Parameter(Mandatory)][ValidateSet('stores', 'open')][string]$Scenario,
  [string]$Out,
  [int]$Port = 9333
)
if (-not $Out) { $Out = "$PSScriptRoot\..\.validation" }
. "$PSScriptRoot\harness.ps1"

function Write-Store([string]$file, [string]$text) {
  $path = "$stores\$file"
  New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
  [IO.File]::WriteAllText($path, $text, (New-Object Text.UTF8Encoding $false))
}
function Copy-Program([string]$file) {
  $path = "$stores\$file"
  New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
  Copy-Item $game $path
  $path
}
function Add-SteamGame([string]$library, [int]$id, [string]$name, [string]$folder) {
  Write-Store "$library\steamapps\appmanifest_$id.acf" "`"AppState`"`n{`n`t`"appid`"`t`t`"$id`"`n`t`"name`"`t`t`"$name`"`n`t`"StateFlags`"`t`t`"4`"`n`t`"installdir`"`t`t`"$folder`"`n}`n"
}
function Start-Game([string]$file) {
  $started = Start-Process $file -PassThru
  $shown = Wait-For { [Win]::Find($started.Id, 'PlayprintTestWindow', $true) }
  if (-not $shown) { throw "No window for $file" }
  $shown
}
function Click([string]$selector) { [void](Invoke-Page "document.querySelector('$selector').click()") }
function Get-Text([string]$selector) { Invoke-Page "document.querySelector('$selector')?.textContent ?? ''" }
function Get-Game([string]$name) { (Get-Overview).games | Where-Object name -eq $name }
function Update-Games {
  if (-not (Invoke-Page "document.querySelector('#refresh') !== null")) {
    if (Invoke-Page "document.querySelector('#back') !== null") { Click '#back' }
    [void](Wait-For { Invoke-Page "document.querySelector('#stores') !== null" })
    Click '#stores'
    [void](Wait-For { Invoke-Page "document.querySelector('#refresh') !== null" })
  }
  Click '#refresh'
  Start-Sleep -Milliseconds 300
  [void](Wait-For { -not (Get-Overview).detecting })
}
function Save-Page([string]$name) { & node "$PSScriptRoot\page.mjs" $Port shot "$Out\$name.png" }
function Get-DataText {
  (Get-ChildItem $data -Filter 'playprint*' -File | ForEach-Object {
      $stream = [IO.File]::Open($_.FullName, 'Open', 'Read', 'ReadWrite')
      $reader = New-Object IO.StreamReader($stream, [Text.Encoding]::UTF8)
      $reader.ReadToEnd(); $reader.Close()
    }) -join ''
}

function Test-Stores {
  $escaped = $stores -replace '\\', '\\'
  Write-Store 'Steam\steamapps\libraryfolders.vdf' "`"libraryfolders`"`n{`n`t`"0`"`n`t{`n`t`t`"path`"`t`t`"$escaped\\Steam`"`n`t}`n`t`"1`"`n`t{`n`t`t`"path`"`t`t`"$escaped\\Autre disque`"`n`t}`n}`n"
  Add-SteamGame 'Steam' 10 'Étoile & Épée' 'Etoile'
  $launcher = Copy-Program 'Steam\steamapps\common\Etoile\Launcher.exe'
  $starter = Copy-Program 'Steam\steamapps\common\Etoile\Etoile.exe'
  $real = Copy-Program 'Steam\steamapps\common\Etoile\Etoile\Binaries\Win64\Etoile-Win64-Shipping.exe'
  Add-SteamGame 'Autre disque' 20 'Lune rousse' 'Lune'
  [void](Copy-Program 'Autre disque\steamapps\common\Lune\lune_dx11.exe')
  $moon = Copy-Program 'Autre disque\steamapps\common\Lune\lune_dx12.exe'
  Add-SteamGame 'Steam' 228980 'Steamworks Common Redistributables' 'Steamworks Shared'
  [void](Copy-Program 'Steam\steamapps\common\Steamworks Shared\tool.exe')
  $comet = Copy-Program 'Epic\Comete\Jeu\comete.exe'
  [void](Copy-Program 'Epic\Comete\demarrer.exe')
  Write-Store 'ProgramData\Epic\EpicGamesLauncher\Data\Manifests\A1.item' (@{ AppName = 'Comet'; DisplayName = 'Comète'; InstallLocation = "$stores\Epic\Comete"; LaunchExecutable = 'demarrer.exe' } | ConvertTo-Json)
  $wow = Copy-Program 'Programs\World of Warcraft\_retail_\Wow.exe'
  $fake = Copy-Program 'Ailleurs\Wow.exe'

  $script:process = Start-App
  $found = Wait-For { Get-Overview | Where-Object { $_.sources.Count -eq 3 -and -not $_.detecting } }
  Check 'Steam on two libraries, Epic and World of Warcraft are found' ($found.games.Count -eq 4 -and -not ($found.games | Where-Object name -match 'Redistributables')) (($found.sources | ForEach-Object { "$($_.source) $($_.found)" }) -join ', ')
  Check 'The AppID is kept' (($found.games | Where-Object name -eq 'Lune rousse').sourceId -eq '20')
  Check 'Finding games creates no time' ($found.totalMs -eq 0 -and $found.recent.Count -eq 0)
  [void](Wait-For { Invoke-Page "document.querySelector('#confirm') !== null" })
  Save-Page 'detection-jeux-trouves'

  $front = Start-Game $launcher
  Hold $front 5
  $front = Start-Game $starter
  Hold $front 5
  $front = Start-Game $fake
  Hold $front 5
  Check 'A launcher, a starter and a Wow.exe elsewhere count nothing' ((Get-Overview).recent.Count -eq 0)
  $front = Start-Game $real
  Hold $front 6
  Check 'The real game deeper in the folder counts by itself' ((Get-Overview).status.game -eq 'Étoile & Épée')
  Update-Games
  Hold $front 4
  $now = Get-Overview
  Check 'Actualiser during a game keeps its session' ($now.recent.Count -eq 1 -and $now.recent[0].open -and $now.games.Count -eq 4)

  # A question: nothing counts, then the player answers on the screen.
  $front = Start-Game $moon
  Hold $front 5
  Check 'Two plausible files count nothing' ((Get-Overview).recent.Count -eq 1 -and (Get-Game 'Lune rousse').state -eq 'confirm')
  $id = (Get-Game 'Lune rousse').id
  # The panel of the stores is still open.
  [void](Invoke-Page "document.querySelector('.dialog-end .button')?.click()")
  [void](Invoke-Page "[...document.querySelectorAll('.questions button')].find(b => b.ariaLabel === 'Choisir le fichier de Lune rousse').click()")
  [void](Wait-For { Invoke-Page "document.querySelectorAll('input[name=file-$id]').length === 2" })
  [void](Invoke-Page "[...document.querySelectorAll('.choices label')].find(l => l.textContent === 'lune_dx12.exe').querySelector('input').click()")
  Save-Page 'detection-question'
  [void](Invoke-Page "[...document.querySelectorAll('.dialog button')].find(b => b.textContent === 'C’est ce fichier').click()")
  [void](Wait-For { (Get-Game 'Lune rousse').state -eq 'ready' })
  Start-Sleep -Milliseconds 300
  Check 'The keyboard focus is not lost with the question' (Invoke-Page "document.activeElement !== document.body")
  Hold $front 6
  Check 'Once answered, the game counts' ((Get-Overview).status.game -eq 'Lune rousse')

  $epic = Get-Game 'Comète'
  $files = Invoke-Page "window.__TAURI_INTERNALS__.invoke('game_files', { game: $($epic.id) })"
  Check 'Epic: the listed file comes first in the question' ($epic.state -eq 'confirm' -and $files[0] -eq 'demarrer.exe' -and $files.Count -eq 2)
  [void](Invoke-Page "window.__TAURI_INTERNALS__.invoke('choose_game_file', { game: $($epic.id), file: 'Jeu\\comete.exe' })")
  $front = Start-Game $comet
  Hold $front 6
  Check 'Epic: the confirmed file counts' ((Get-Overview).status.game -eq 'Comète')
  $front = Start-Game $wow
  Hold $front 6
  Check 'World of Warcraft counts from its own folder' ((Get-Overview).status.game -eq 'World of Warcraft')

  # Ignored, damaged, uninstalled: then everything read again.
  $wowId = (Get-Game 'World of Warcraft').id
  Use-GameMenu $wowId "#ignore-$wowId"
  Write-Store 'Autre disque\steamapps\appmanifest_20.acf' '"AppState" { "app'
  Remove-Item "$stores\Steam\steamapps\appmanifest_10.acf"
  Update-Games
  $after = Get-Overview
  Check 'Refreshing un-ignores nothing and adds nothing' ($after.games.Count -eq 4 -and ($after.games | Where-Object id -eq $wowId).ignored)
  Check 'A damaged file is told and its game stays' ($after.sources[0].state -eq 'partial' -and ($after.games | Where-Object name -eq 'Lune rousse').state -eq 'ready') (Get-Text '.stores li')
  Check 'Epic is not affected' ($after.sources[1].state -eq 'ready' -and $after.sources[1].found -eq 1)
  Remove-Item "$stores\Autre disque\steamapps\appmanifest_20.acf"
  Update-Games
  $gone = Get-Game 'Étoile & Épée'
  Check 'An uninstalled game keeps its history' ($gone.state -eq 'uninstalled' -and @((Get-Overview).recent | Where-Object game -eq 'Étoile & Épée').Count -eq 1)
  Start-Sleep -Milliseconds 300
  Save-Page 'detection-apres-changements'
}

function Test-Open {
  $wanted = Copy-Program 'Hors magasin\independant.exe'
  $other = Copy-Program 'Hors magasin\jamais-choisi.exe'
  $script:process = Start-App
  [void](Start-Game $other)
  $front = Start-Game $wanted
  Click '#add'
  [void](Wait-For { Invoke-Page "document.querySelector('#add-open') !== null" })
  Click '#add-open'
  [void](Wait-For { Invoke-Page "document.querySelectorAll('input[name=window]').length > 0" })
  $list = Invoke-Page "window.__TAURI_INTERNALS__.invoke('open_windows')"
  $paths = @($list.windows | ForEach-Object path)
  Check 'The list has the open programs, without Playprint or Windows' ($paths -contains $wanted -and $paths -contains $other -and -not ($paths | Where-Object { $_ -match '\\playprint(-test|-dev)?\.exe$' -or $_ -like "$env:SystemRoot\*" })) "$($paths.Count) windows"
  # The screenshot must not show what else is open on this PC.
  [void](Invoke-Page "document.querySelectorAll('.choices label').forEach(l => { if (!l.title.includes('Hors magasin')) l.style.display = 'none'; })")
  [void](Invoke-Page "[...document.querySelectorAll('.choices label')].find(l => l.title.endsWith('independant.exe')).querySelector('input').click()")
  [void](Wait-For { Invoke-Page "document.querySelector('#name') !== null" })
  [void](Invoke-Page "(() => { const f = document.querySelector('#name'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(f, 'Mon jeu à moi'); f.dispatchEvent(new Event('input', { bubbles: true })); })()")
  Save-Page 'ajouter-un-jeu-ouvert'
  [void](Invoke-Page "document.querySelector('form button.primary').click()")
  $added = Wait-For { Get-Game 'Mon jeu à moi' }
  Check 'The chosen window becomes a game' ($added.path -eq $wanted)
  Check 'The list is gone from the screen' (Invoke-Page "document.querySelectorAll('input[name=window]').length === 0")
  Hold $front 6
  Check 'It counts' ((Get-Overview).status.game -eq 'Mon jeu à moi')
  $process | Stop-Process -Force
  $process.WaitForExit()
  Start-Sleep 2
  $script:process = Start-App
  Hold $front 6
  $kept = Get-Overview
  Check 'After a restart: same game, new session' ($kept.games.Count -eq 1 -and $kept.recent.Count -eq 2 -and $kept.recent[0].open)
  $text = Get-DataText
  Check 'No trace of the windows not chosen nor of a window title' ($text -match 'independant' -and $text -notmatch 'jamais-choisi' -and $text -notmatch 'tre de test Playprint')
}

$failures = 0
Initialize-Test
try {
  switch ($Scenario) { 'stores' { Test-Stores } 'open' { Test-Open } }
} finally {
  Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith("$stores\", 'OrdinalIgnoreCase') } | Stop-Process -Force
  Stop-Test
  Start-Sleep 2
  Remove-TestData
  # A stopped program can hold its file for a moment. An error here would hide the
  # reason of the stop; what is left is refused, and named, at the next start.
  [void](Wait-For { Remove-Item -Recurse -Force $stores -ErrorAction SilentlyContinue; -not (Test-Path $stores) })
}
"`n$failures failure(s)"
exit $failures
