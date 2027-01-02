# The timer, the pause, the session, its deletion, and the same totals everywhere.

# Every total the app gives, and what two screens write for the game.
function Get-Totals([int]$id) {
  $overview = Get-Overview
  $row = $overview.games | Where-Object id -eq $id
  $history = Invoke-App 'history' @{ game = $id; span = @{ kind = 'all' }; offset = 0; limit = $row.sessions + 50 }
  $week = Invoke-App 'stats' @{ period = @{ kind = 'week' } }
  Open-Game $id
  $page = Get-Text '.figures dd'
  Open-Screen 'games'
  $card = Get-Text "#game-$id .card-bottom b"
  [pscustomobject]@{
    all = $overview.totalMs
    games = ($overview.games | Measure-Object totalMs -Sum).Sum
    game = $row.totalMs
    history = [long](($history.rows | Where-Object counted | Measure-Object durationMs -Sum).Sum)
    week = $week.totalMs
    bars = ($week.bars | Measure-Object totalMs -Sum).Sum
    page = $page; card = $card
  }
}
function Test-Agree($totals) {
  $totals.all -eq $totals.games -and $totals.game -eq $totals.history -and $totals.week -eq $totals.bars -and
  ($totals.page -replace '\s') -eq ($totals.card -replace '\s')
}
function Write-Totals($totals) { "tout $($totals.all), jeu $($totals.game), 7 jours $($totals.week), fiche « $($totals.page) », Jeux « $($totals.card) »" }

function Test-Counting {
  Use-InventedData
  $process = Open-App $app
  Invoke-App 'add_game' @{ name = 'Jeu de test'; path = $game } | Out-Null
  $id = ((Get-Overview).games | Where-Object name -eq 'Jeu de test').id
  # Played once already, so that it is a card and has a history.
  $front = Start-Game
  Open-Screen 'overview'
  Hold $front 6
  $first = Get-Timer
  Hold $front 3
  $second = Get-Timer
  Check 'Le chronomètre avance chaque seconde' ($first -ge 0 -and $second - $first -ge 2 -and $second - $first -le 5) "$first s puis $second s"
  Save-Window '1-en-jeu'
  Hold $front 26
  Click '#pause'
  $paused = Get-Overview
  $session = $paused.recent[0]
  Check 'La pause termine la session, qui est comptée' ($paused.status.kind -eq 'paused' -and -not $session.open -and $session.counted) ('{0:n1} s' -f ($session.durationMs / 1000))
  Hold $front 5
  $after = Get-Overview
  Check "Rien n'est compté pendant la pause" ($after.totalMs -eq $paused.totalMs -and $after.recent.Count -eq $paused.recent.Count)
  Close-Game
  Click '#pause'

  $with = Get-Totals $id
  Check 'Mêmes totaux partout, session comprise' ((Test-Agree $with) -and $with.game -eq $session.durationMs) (Write-Totals $with)
  Close-App $process
  $process = Open-App $app
  $again = Get-Totals $id
  Check 'Les mêmes après un arrêt et une réouverture' ((Test-Agree $again) -and $again.all -eq $with.all) (Write-Totals $again)

  Open-Game $id
  Save-Window '2-session-enregistree'
  # Its only session: the list is empty afterwards.
  Request-Deletion
  # Once it has faded in.
  [Guard]::Rest(300)
  Save-Window '3-supprimer'
  Click '#delete'
  $empty = Wait-For { Get-Overview | Where-Object { ($_.games | Where-Object id -eq $id).sessions -eq 0 } }
  [Guard]::Rest(300)
  $week = Invoke-App 'stats' @{ period = @{ kind = 'week' } }
  Check 'La session supprimée quitte tous les totaux' ($empty -and $empty.totalMs -eq $with.all - $session.durationMs -and $week.totalMs -eq $with.week - $session.durationMs) "tout $($empty.totalMs), 7 jours $($week.totalMs)"
  Save-Window '4-apres-suppression'
  Close-App $process
}
