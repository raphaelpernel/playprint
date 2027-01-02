# The real pages of the installer, for the player who looks at them: `npm run
# setup:pages`. Three parts with the test identity: an installation, one over an older
# version, an uninstallation. The player clicks, this script never does. It knows each
# page by its controls, keeps a picture of that window alone, and states what it reads.
# A test setup refuses by itself any other folder than the one of its pass: here a doubt
# is written, and never stops the player. What it reads of a real window is tried out of
# sight by `npm run pages:probe`.
#
# The same setups, guards, marks and cleaning as `try.ps1`, which explains them. At the
# end, only the pictures and the report are left.

# Milliseconds: between two looks, then for a page to be whole before its picture.
$pagesPause = 50
$pagesRest = 200
$pageNames = @{ bienvenue = 'Bienvenue'; 'deja-installe' = 'Déjà installé'; dossier = 'Le dossier'; progression = 'La progression'; fin = 'La fin'; confirmation = 'La confirmation'; message = 'Un message' }

# What it is about to do, said before anything, and by `-Check` too.
function Get-PagesPlan {
  "Les pages de l'installateur, avec toi : trois parties, environ deux minutes. C'est toi qui cliques."
  '1. Installer Playprint Test 9.0.0.'
  '2. Installer Playprint Test 9.1.0 par-dessus.'
  '3. Désinstaller Playprint Test.'
  "Une image de chaque page est gardée : cette fenêtre seule, jamais l'écran. Ton Playprint et tes heures ne sont pas touchés."
  'Ctrl+C dans ce terminal arrête et range tout.'
}

# What the setups of this pass run, the copy of itself that an uninstaller starts
# included, and not the app.
function Get-Wizards {
  $setups = $tryOld, $tryNew | ForEach-Object { [IO.Path]::GetFullPath($_) }
  foreach ($id in [Own]::Pids()) {
    $path = (Get-Process -Id $id -ErrorAction SilentlyContinue).Path
    if ($path -and ($path -in $setups -or $path.StartsWith("$Out\", 'OrdinalIgnoreCase')) -and $path -ne $installed) { $id }
  }
}
function Get-Dialog([int]$id) { [Win]::Find($id, '#32770', $true) }
function Read-Controls([IntPtr]$window) { [Win]::Controls($window) }
function Clear-Box([IntPtr]$window, $box) { [Win]::Untick($window, $box.Window) }
function Save-Page([IntPtr]$window, [string]$called) { [Win]::TryShot($window, "$Out\$($folders[$current])\$called.png") }

# The numbers are those of NSIS: 1037 is the title over each page, out of sight on the
# first and the last. Nothing while a page is taking the place of another one.
function Get-PageKind($controls) {
  $shown = @($controls | Where-Object Shown)
  if ($shown | Where-Object Class -eq 'SysTreeView32') { return 'parcourir' }
  $title = $controls | Where-Object Id -eq 1037
  if (-not $title) { return $(if ($shown | Where-Object { $_.Class -eq 'Static' -and $_.Id -in -1, 65535 -and $_.Text }) { 'message' }) }
  if ($title.Shown) {
    if ($shown | Where-Object { $_.Id -eq 1004 -and $_.Class -eq 'msctls_progress32' }) { return 'progression' }
    if ($shown | Where-Object { $_.Id -eq 1019 }) { return 'dossier' }
    if ($shown | Where-Object { $_.Id -eq 1000 -and $_.Class -eq 'Edit' }) { return 'confirmation' }
    if (@($shown | Where-Object Kind -eq 'choice').Count -eq 2) { return 'deja-installe' }
    return
  }
  if (@($shown | Where-Object Kind -eq 'box').Count -eq 2) { return 'fin' }
  if (@($shown | Where-Object { $_.Class -eq 'Static' -and $_.Text }).Count -ge 2 -and -not ($shown | Where-Object Kind -eq 'box')) { 'bienvenue' }
}
$formal = '(?i)(?<!\p{L})(vous|votre|vos|veuillez)(?!\p{L})|(?<!\p{L})(?!chez|assez|nez)\p{L}{2,}ez(?!\p{L})'
# What can be read on a page: a sentence, and $true or $false. For a choice, $null when
# nobody can tell: it is read at the first look and with the picture, and the player may
# have changed it before either.
function Get-Chosen($looks, [bool]$wanted) {
  $seen = @($looks | Where-Object { $_ })
  if (-not $seen) { return $false }
  if (-not ($seen | Where-Object Checked -ne $wanted)) { return $true }
}
function Get-PageFacts([string]$kind, $first, $controls) {
  $shown = @($controls | Where-Object Shown)
  $said = @($shown | Where-Object { $_.Id -ne 1019 -and $_.Class -ne 'Edit' } | ForEach-Object Text) -join "`n"
  , @('Aucun « vous »', ($said -notmatch $formal))
  if ($kind -eq 'deja-installe') {
    $over = foreach ($look in $first, $controls) { $look | Where-Object { $_.Shown -and $_.Kind -eq 'choice' -and $_.Text -like 'Installer par-dessus*' } }
    , @('« Installer par-dessus » est coché au départ', (Get-Chosen $over $true))
  }
  if ($kind -eq 'confirmation') {
    $box = $shown | Where-Object Kind -eq 'box'
    $field = $shown | Where-Object Id -eq 1000
    $boxes = foreach ($look in $first, $controls) { $look | Where-Object { $_.Shown -and $_.Kind -eq 'box' } }
    , @('« Effacer » n''est pas coché au départ', (Get-Chosen $boxes $false))
    , @('« Effacer » ne touche pas le dossier', ($box -and $box.Place.T -gt $field.Place.B))
  }
}
function Add-Fact([string]$what, [bool]$ok) {
  # A stop closes the windows: what is read from then on is not judged.
  [Guard]::Check()
  Write-Line "$(if ($ok) { 'OK  ' } else { 'RATÉ' })  $what"
  # The other pages are still worth seeing: the first one names the end.
  if (-not $ok -and -not $tryFailed) { $script:tryFailed = $what }
}

# Neither a failure nor a success: the end is then "Pas concluant".
function Add-Unseen([string]$what) {
  [Guard]::Check()
  Write-Line "PAS VU  $what"
  $script:unseen += $what
}

# Something to read in the report, said once. It changes neither the course nor its end.
function Add-Note([string]$what) {
  if ($what -in $notes) { return }
  [Guard]::Check()
  $script:notes += $what
  Write-Line "NOTE  $what"
}
# What the field of the folder holds, when it is not what was asked for. Each field of
# that number, as it is, a second one that is empty or hidden too: the report must be
# enough to know why. One that is alone and empty is a page that is being made.
function Add-FolderNote($controls) {
  $fields = @($controls | Where-Object Id -eq 1019)
  if (-not $fields -or ($fields.Count -eq 1 -and $fields[0].Text -in '', $install)) { return }
  $seen = @($fields | ForEach-Object { "« $($_.Text) » ($($_.Class)$(if (-not $_.Shown) { ', caché' }), $($_.Text.Length) caractères)" }) -join ', '
  Add-Note "Le dossier écrit sur la page n'est pas celui de l'essai, ou il est écrit deux fois. Attendu : « $install ». Lu : $seen. L'installateur refuse de lui-même tout autre dossier."
}

# One page, the first time it is there. Without its picture it is not shown yet: it is
# tried again as long as the page is there. `$first` is how it was at the first look.
function Show-Page([IntPtr]$window, [string]$kind, $first) {
  # The progress may be over in a second: it does not wait.
  if ($kind -ne 'progression') {
    [Guard]::Rest($pagesRest)
    if ((Get-PageKind (Read-Controls $window)) -ne $kind) { return }
  }
  # Once, and before the picture: what was read stays true without it.
  if ($kind -notin $judged) {
    $script:judged += $kind
    Write-Line ''
    foreach ($fact in Get-PageFacts $kind $first (Read-Controls $window)) {
      $what = "$($pageNames[$kind]) : $($fact[0])"
      if ($null -eq $fact[1]) { Add-Unseen "$what. Toi ou l'installateur ?" } else { Add-Fact $what $fact[1] }
    }
  }
  if (-not (Save-Page $window ('{0:00}-{1}-{2}' -f ($picture + 1), $part, $kind))) { $script:blind += $kind; return }
  $script:picture++
  Write-Line "      $($pageNames[$kind]) : image gardée."
  $script:shown += $kind
  if ($kind -eq 'fin') { Write-Line '      Je décoche « Ouvrir », rien ne doit s''ouvrir ici. L''autre case n''a pas d''effet pendant ces essais. Clique sur « Terminer ».' }
}
# From its start until nothing of it runs any more.
function Show-Wizard([string]$called, [string]$file, [string[]]$options, [string[]]$expected) {
  $script:part = $called
  $script:shown = @()
  $script:blind = @()
  $script:judged = @()
  $script:erases = $false
  $firsts = @{}
  # It has a window: a stop closes it at once.
  [Own]::Installing = $false
  [void](Start-Own $file $options)
  $none = 0
  while ($none -lt 3) {
    [Guard]::Check()
    $wizards = @(Get-Wizards)
    $none = if ($wizards) { 0 } else { $none + 1 }
    foreach ($id in $wizards) {
      $window = Get-Dialog $id
      if ($window -eq [IntPtr]::Zero) { continue }
      $controls = Read-Controls $window
      $kind = Get-PageKind $controls
      if (-not $kind) { continue }
      if ($kind -eq 'parcourir') { Add-Note 'La liste des dossiers est ouverte. Ferme-la avec « Annuler » : cet essai ne s''installe que dans le dossier déjà écrit.'; continue }
      if ($kind -eq 'dossier') { Add-FolderNote $controls }
      if ($kind -ne 'message' -and $kind -notin $expected) { Add-Note "La page « $($pageNames[$kind]) » n'était pas prévue dans cette partie ($part)." }
      if (-not $firsts[$kind]) { $firsts[$kind] = $controls }
      if ($kind -notin $shown) { Show-Page $window $kind $firsts[$kind] }
      $controls = Read-Controls $window
      $boxes = @($controls | Where-Object { $_.Shown -and $_.Kind -eq 'box' })
      if ($kind -eq 'confirmation' -and $boxes) { $script:erases = $boxes[0].Checked }
      if ($kind -eq 'fin' -and $kind -in $shown) { $boxes | Where-Object { $_.Checked -and $_.Text -like 'Ouvrir*' } | ForEach-Object { Clear-Box $window $_ } }
    }
    # A click that came before the box was cleared.
    foreach ($one in Get-TestApps) { Write-Line '      Playprint Test s''est ouvert : je le ferme.'; Close-App $one }
    [Guard]::Rest($pagesPause)
  }
}
# Once its window is gone: what was missed. The next parts are still worth seeing.
function Add-Missed([string[]]$expected) {
  [Guard]::Check()
  foreach ($kind in $expected | Where-Object { $_ -notin $shown }) {
    if ($kind -in $blind) {
      if ($kind -ne 'progression') { Add-Unseen "l'image de la page « $($pageNames[$kind]) » manque : sa fenêtre est partie avant ($part)"; continue }
      Write-Line '      La progression est passée trop vite : son image manque.'
      continue
    }
    if ($kind -ne 'progression') { Add-Unseen "la page « $($pageNames[$kind]) » est passée trop vite ($part)"; continue }
    Write-Line '      La progression est passée trop vite pour une image.'
  }
}
function Test-Installed([string]$version) {
  $now = Get-ItemProperty -LiteralPath $entry -ErrorAction SilentlyContinue
  (Test-Path -LiteralPath $installed) -and $now.DisplayVersion -eq $version -and $now.UninstallString -ceq "`"$install\uninstall.exe`""
}
function Test-Pages {
  $script:picture = 0
  $script:tryFailed = ''
  $script:tryDone = $false
  $script:unseen = @()
  $script:notes = @()
  $left = 'cette partie n''est pas allée au bout : elle a été annulée ou fermée.'
  # Again, right before the first setup runs.
  $why = Get-SourceRefusal $tryFolder "$(& git --no-optional-locks -C "$PSScriptRoot\..\.." rev-parse HEAD)"
  if ($why) { throw $why }
  Write-Line 'Chaque fenêtre s''ouvre devant toi, ou clignote dans la barre des tâches. Regarde, puis clique. Laisse le dossier et les choix tels quels.'
  # No shortcut anywhere, and this folder is the one of the pass.
  $options = '/NS', "/D=$install"

  Write-Line "`r`n1. Installer la 9.0.0 : « Suivant » deux fois, puis « Terminer »."
  $wanted = 'bienvenue', 'dossier', 'progression', 'fin'
  Show-Wizard 'installation' $tryOld $options $wanted
  # Without it there is nothing to install over, nor to uninstall.
  if (-not (Test-Installed '9.0.0')) { throw $left }
  Add-Missed $wanted

  Write-Line "`r`n2. Installer la 9.1.0 par-dessus : garde le choix déjà coché. « Suivant » trois fois, puis « Terminer »."
  $wanted = 'bienvenue', 'deja-installe', 'dossier', 'progression', 'fin'
  Show-Wizard 'par-dessus' $tryNew $options $wanted
  # Gone is a failure, even if this part was left or a page was missed.
  $isOver = Test-Installed '9.1.0'
  $state = Get-State $Out $data
  if ($isOver -or $state -in 'absent', 'other') { Add-Fact 'Installer par-dessus n''efface pas les données' ($state -eq 'ours') }
  if ($isOver) { Add-Missed $wanted }
  elseif (Test-Installed '9.0.0') { Add-Unseen "l'installation par-dessus : $left" }
  else { throw $left }

  Write-Line "`r`n3. Désinstaller : « Désinstaller », puis la fenêtre se ferme toute seule."
  $wanted = 'confirmation', 'progression'
  Show-Wizard 'desinstallation' "$install\uninstall.exe" $null $wanted
  if ((Test-There $installed) -or (Test-Path -LiteralPath $entry)) { throw $left }
  Add-Missed $wanted
  # Ticked by the player: what it erases is invented, and theirs to try. The last look
  # is not the click: what does not agree with it may have been ticked in between.
  $stays = (Get-State $Out $data) -eq 'ours'
  if ($erases -and -not (Test-There $data)) { Add-Fact '« Effacer » vu coché, les données sont parties' $true }
  elseif (-not $erases -and $stays) { Add-Fact '« Effacer » vu non coché, les données restent' $true }
  elseif ($stays) { Add-Unseen 'pourquoi les données restent : « Effacer » était coché au dernier regard' }
  else { Add-Unseen 'ce qui a effacé les données : « Effacer » n''était pas coché au dernier regard' }
  Write-Line "`r`nC'est fini, merci. Les images sont dans $Out\$($folders[$current])"
  if ($unseen) { throw "pas vu : $($unseen[0])" }
  $script:tryDone = $true
}

# After the places of the pass: what it installed, and what it gave to the setups, all
# made by `New-Own`. Says what is left.
function Clear-Pages {
  for ($turn = 0; $turn -lt 20; $turn++) {
    if ($turn) { Start-Sleep -Milliseconds 250 }
    foreach ($one in $owned) { if (Test-There $one) { Remove-Tree $one } }
    if (-not ($owned | Where-Object { Test-There $_ })) { return }
  }
  $owned | Where-Object { Test-There $_ }
}
