# The window, with the real mouse.

function Get-Size { $f = [Win]::Frame($window); [pscustomobject]@{ L = $f.L; T = $f.T; R = $f.R; B = $f.B; W = $f.R - $f.L; H = $f.B - $f.T } }
function Test-Near([double]$a, [double]$b, [double]$by = 16) { [Math]::Abs($a - $b) -le $by }
# The middle of something in the page, in pixels of the screen.
function Get-Point([string]$selector) {
  $box = Invoke-Page "(() => { const b = document.querySelector('$selector').getBoundingClientRect(); return [(b.left + b.width / 2) * devicePixelRatio, (b.top + b.height / 2) * devicePixelRatio]; })()"
  $client = [Win]::Client($window)
  [int]($client.L + $box[0]), [int]($client.T + $box[1])
}
function Move-Edge([int]$code, [int]$dx, [int]$dy) {
  $at = [Win]::Edge($window, $code)
  if (-not $at) { return $false }
  [Win]::Drag($at[0], $at[1], $dx, $dy)
  $true
}

function Test-Window {
  Use-InventedData
  $process = Open-App $app
  $mouse = [System.Windows.Forms.Cursor]::Position
  if (-not [Win]::Focus($window)) { throw 'INCONCLUSIVE: Windows kept another window in front.' }
  $scale = Invoke-Page 'devicePixelRatio'
  [Win]::Resize($window, 1100 * $scale, 720 * $scale)
  [Guard]::Rest(300)

  $before = Get-Size
  $bar = Get-Point '.window-bar .drag'
  [Win]::Drag($bar[0], $bar[1], 90, 60)
  $after = Get-Size
  Check 'La fenêtre suit la souris, sans changer de taille' ((Test-Near ($after.L - $before.L) 90) -and (Test-Near ($after.T - $before.T) 60) -and $after.W -eq $before.W -and $after.H -eq $before.H) "$($after.L - $before.L), $($after.T - $before.T)"

  $free = [Win]::FreeArea($window)
  $bar = Get-Point '.window-bar .drag'
  [Win]::DoubleClick($bar[0], $bar[1])
  $big = Wait-For { if ([Win]::IsZoomed($window)) { Get-Size } } 3
  Check "Le double-clic l'agrandit sans cacher la barre des tâches" ($big -and (Test-Near $big.B $free.B 2) -and (Test-Near $big.R $free.R 2) -and (Test-Near $big.T $free.T 2))
  Save-Window '1-agrandie'
  $bar = Get-Point '.window-bar .drag'
  [Win]::DoubleClick($bar[0], $bar[1])
  [void](Wait-For { -not [Win]::IsZoomed($window) } 3)
  $back = Get-Size
  Check 'Un second double-clic lui rend sa taille' ($back.W -eq $after.W -and $back.H -eq $after.H)

  $button = Get-Point '.window-bar button:nth-of-type(2)'
  Check 'Windows reconnaît le bouton Agrandir (dispositions)' ([Win]::Hit($window, $button[0], $button[1]) -eq 9)
  [Win]::Click($button[0], $button[1], $false)
  Check "Le bouton Agrandir l'agrandit" ([bool](Wait-For { [Win]::IsZoomed($window) } 3))
  $button = Get-Point '.window-bar button:nth-of-type(2)'
  [Win]::Click($button[0], $button[1], $false)
  Check 'Il lui rend sa taille' ([bool](Wait-For { -not [Win]::IsZoomed($window) } 3))

  # Edge, move of the mouse, what must change and by how much.
  foreach ($one in @(
      @('droit', 11, 50, 0, 'R', 50), @('gauche', 10, -50, 0, 'L', -50),
      @('du bas', 15, 0, 30, 'B', 30), @('du haut', 12, 0, -30, 'T', -30))) {
    $before = Get-Size
    $moved = Move-Edge $one[1] $one[2] $one[3]
    $after = Get-Size
    $side = $one[4]
    $others = 'L', 'T', 'R', 'B' | Where-Object { $_ -ne $side -and -not (Test-Near $after.$_ $before.$_ 2) }
    Check "Le bord $($one[0]) se tire" ($moved -and (Test-Near ($after.$side - $before.$side) $one[5]) -and -not $others) "$($after.$side - $before.$side) pixels"
  }
  $moved = Move-Edge 17 -1200 -900
  $least = Invoke-Page '[innerWidth, innerHeight]'
  Check 'Elle s''arrête à sa taille minimale' ($moved -and (Test-Near $least[0] 1024 2) -and (Test-Near $least[1] 680 2)) ($least -join ' x ')
  Save-Window '2-taille-minimale'

  $cross = Get-Point '.window-bar .close'
  [Win]::Click($cross[0], $cross[1], $false)
  Check 'Fermer la cache et le suivi continue' ([bool](Wait-For { -not [Win]::IsWindowVisible($window) } 3) -and -not $process.HasExited -and (Get-Overview).active)
  [void](Start-Build $app)
  $shown = Wait-For { [Win]::IsWindowVisible($window) }
  [Guard]::Rest(1200)
  $running = @(Get-Process playprint-test -ErrorAction SilentlyContinue)
  Check 'Un second lancement la ramène, sans second programme' ($shown -and $running.Count -eq 1 -and $running[0].Id -eq $process.Id)

  Invoke-TrayMenu $process.Id 'Quitter' "$Out\fenetre\3-menu.png"
  Check '« Quitter » arrête Playprint' ($process.WaitForExit(5000)) "icône : $trayText"
  [Win]::PutCursor($mouse.X, $mouse.Y)
}
