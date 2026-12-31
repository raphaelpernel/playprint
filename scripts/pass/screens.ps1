# Every screen of the real window, both themes and two sizes, with pictures from
# `cover:`, one of them downloaded. Then the first moments of the window.

function Set-PageSize([int]$width, [int]$height) {
  $scale = Invoke-Page 'devicePixelRatio'
  [Win]::Resize($window, [Math]::Round($width * $scale), [Math]::Round($height * $scale))
  [bool](Wait-For { Invoke-Page "Math.abs(innerWidth - $width) <= 1 && Math.abs(innerHeight - $height) <= 1" } 3)
}
$sizes = @((1280, 800), (1024, 680))

function Save-Screens([string]$theme, $games) {
  $pictures = @()
  $fits = $true
  foreach ($size in $sizes) {
    $label = "$theme-$($size[0])x$($size[1])"
    Check "La page fait $($size[0]) x $($size[1])" (Set-PageSize $size[0] $size[1])
    foreach ($screen in 'overview', 'games', 'settings') {
      Open-Screen $screen
      $pictures += Wait-Pictures
      $fits = $fits -and (Test-Fits)
      [Guard]::Rest(300)
      Save-Window "$label-$(@{ overview = 'apercu'; games = 'jeux'; settings = 'reglages' }[$screen])"
    }
    foreach ($one in $games.Keys) {
      Open-Game $games[$one]
      $pictures += Wait-Pictures
      $fits = $fits -and (Test-Fits)
      [Guard]::Rest(300)
      Save-Window "$label-fiche-$one"
    }
  }
  $total = @{}
  foreach ($kind in 'seen', 'drawn', 'cover') { $total[$kind] = ($pictures | Measure-Object $kind -Sum).Sum }
  Check "Thème $theme : toutes les images arrivent par cover:" ($total.seen -gt 0 -and $total.drawn -eq $total.seen -and $total.cover -eq $total.seen) "$($total.drawn) sur $($total.seen)"
  Check "Thème $theme : rien ne dépasse en largeur" $fits
}

function Test-Paint([string]$theme) {
  $process = Start-Build $app
  $seen = [Win]::FirstPaint($process.Id, $windowClass, ($theme -eq 'dark'), 2500, "$Out\ecrans\premier-affichage-$theme")
  Check "Premier affichage $theme, sans éclair" ([int]$seen[0] -ge 10 -and $seen.Count -eq 1) "$($seen[0]) images regardées$(if ($seen.Count -gt 1) { " ; contraires au thème : $($seen[1..3] -join ', ')" })"
  $script:window = [Win]::Find($process.Id, $windowClass, $true)
  $process
}

function Test-Screens {
  Use-InventedData
  $env:PLAYPRINT_TEST_DOWNLOADS = '49520,1055540'
  try {
    $process = Open-App $app
    $overview = Get-Overview
    $id = { param($app) ($overview.games | Where-Object sourceId -eq $app).id }
    $games = [ordered]@{ grande = & $id '900001'; telechargee = & $id '49520'; initiales = & $id '900003' }
    $asked = @(& $id '49520'; & $id '1055540')
    $arrived = Wait-For { $rows = Invoke-App 'covers'; if (@($rows | Where-Object { $_.gameId -in $asked -and $_.cover }).Count) { $rows } } 25
    $downloaded = @($arrived | Where-Object { $_.gameId -in $asked -and $_.cover }).Count
    Check 'Une image téléchargée depuis Steam est gardée et montrée' ($downloaded -ge 1) "$downloaded sur 2 demandées, 10 requêtes au plus"

    Set-AppTheme 'dark'
    Save-Screens 'dark' $games
    Close-App $process
    $process = Test-Paint 'dark'
    [void](Wait-For { Invoke-Page "document.querySelector('#nav-settings') !== null" })
    Set-AppTheme 'light'
    Save-Screens 'light' $games
    Close-App $process
    $process = Test-Paint 'light'
    Close-App $process
  } finally { $env:PLAYPRINT_TEST_DOWNLOADS = $null }

  # The first launch, with the same invented stores and no permission to ask.
  Remove-TestData
  $process = Open-App $app
  foreach ($theme in 'dark', 'light') {
    Invoke-App 'set_theme' @{ theme = $theme } | Out-Null
    foreach ($step in 'welcome', 'games', 'background') {
      Invoke-App 'first_launch_step' @{ step = $step } | Out-Null
      [void](Wait-For { Invoke-Page "document.querySelector('.first')?.dataset.step === '$step'" })
      if ($step -eq 'games') { [void](Wait-For { $now = Get-Overview; -not $now.detecting -and $now.games.Count -eq 6 }) }
      foreach ($size in $sizes) {
        [void](Set-PageSize $size[0] $size[1])
        [void](Wait-Pictures)
        [Guard]::Rest(300)
        Save-Window "$theme-$($size[0])x$($size[1])-premier-lancement-$step"
      }
    }
  }
  Check 'Le premier lancement montre les jeux trouvés' ((Get-Overview).games.Count -eq 6)
  Close-App $process
}
