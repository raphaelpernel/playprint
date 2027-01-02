# Two pictures asked of Steam, ten requests at most. The only block that uses the
# Internet: it is never part of the default pass.

function Test-Covers {
  Use-InventedData
  $env:PLAYPRINT_TEST_DOWNLOADS = '49520,1055540'
  try {
    $process = Open-App $app
    $asked = @((Get-Overview).games | Where-Object sourceId -in '49520', '1055540' | ForEach-Object id)
    $arrived = Wait-For { $rows = @(Invoke-App 'covers' | ForEach-Object { $_ } | Where-Object { $_.gameId -in $asked -and $_.cover }); if ($rows) { $rows } } 25
    Check 'Une image téléchargée depuis Steam est gardée' ([bool]$arrived) "$(@($arrived).Count) sur 2 demandées, 10 requêtes au plus"
    Open-Game $asked[0]
    [void](Wait-Pictures)
    Save-Window 'telechargee'
    Close-App $process
  } finally { $env:PLAYPRINT_TEST_DOWNLOADS = $null }
}
