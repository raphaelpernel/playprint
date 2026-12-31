# The steps inside the page. `rehearse.ps1` runs the same ones on the preview
# page, in a browser without a window.

function Click([string]$selector) {
  if (-not (Wait-For { Invoke-Page "document.querySelector('$selector') !== null" } 5)) { throw "The page has no $selector" }
  [void](Invoke-Page "document.querySelector('$selector').click()")
}
function Get-Text([string]$selector) { Invoke-Page "document.querySelector('$selector')?.textContent ?? ''" }
function Invoke-App([string]$command, $options = @{}) {
  Invoke-Page "window.__TAURI_INTERNALS__.invoke('$command', $($options | ConvertTo-Json -Compress -Depth 5))"
}
# After the next two drawings: what was asked is on the screen.
function Wait-Drawn { [void](Invoke-Page "new Promise((done) => { requestAnimationFrame(() => requestAnimationFrame(() => done(true))); setTimeout(() => done(false), 1000); })") }

# overview, games or settings.
function Open-Screen([string]$screen) {
  Click "#nav-$screen"
  $shown = @{ overview = '.page.overview .hero'; games = '#add'; settings = '#part-about' }[$screen]
  if (-not (Wait-For { Invoke-Page "document.querySelector('$shown') !== null" })) { throw "No screen $screen" }
  Wait-Drawn
}
function Open-Game([int]$id) {
  Open-Screen 'games'
  Click "#game-$id"
  if (-not (Wait-For { Invoke-Page "document.querySelector('.page.game .figures') !== null && document.querySelector('#history') !== null" })) { throw "No page for game $id" }
  Wait-Drawn
}
# The app only, through its own setting: Windows keeps its theme.
function Set-AppTheme([string]$theme) {
  Open-Screen 'settings'
  Click "input[name=theme][value=$theme]"
  $dark = if ($theme -eq 'dark') { 'true' } else { 'false' }
  if (-not (Wait-For { Invoke-Page "matchMedia('(prefers-color-scheme: dark)').matches === $dark" })) { throw "The theme is not $theme" }
}
# Pictures in sight: how many, how many are drawn, how many come from `cover:`.
function Get-Pictures {
  Invoke-Page @"
(() => {
  const seen = [...document.querySelectorAll('.content .cover img')].filter((one) => {
    const box = one.getBoundingClientRect();
    return box.width > 0 && box.bottom > 0 && box.top < innerHeight;
  });
  return {
    seen: seen.length,
    drawn: seen.filter((one) => one.complete && one.naturalWidth > 0).length,
    cover: seen.filter((one) => one.src.startsWith('http://cover.localhost/')).length,
  };
})()
"@
}
function Wait-Pictures {
  [void](Wait-For { $now = Get-Pictures; $now.seen -eq $now.drawn } 5)
  Get-Pictures
}
# Nothing wider than the window, nor than its cell in the history.
function Test-Fits { Invoke-Page "document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.content')].every((one) => one.scrollWidth <= one.clientWidth) && [...document.querySelectorAll('.history td')].every((one) => one.scrollWidth <= one.clientWidth)" }

# Seconds shown by the timer, or -1.
function Get-Timer {
  $text = Get-Text '.tracking-time'
  if ($text -notmatch '^(?:(\d+):)?(\d+):(\d+)$') { return -1 }
  3600 * [int]$Matches[1] + 60 * [int]$Matches[2] + [int]$Matches[3]
}
# The first session of the game whose page is open, up to the question.
function Request-Deletion {
  Click '.delete-session'
  if (-not (Wait-For { Invoke-Page "document.querySelector('#delete') !== null" })) { throw 'No question before deleting' }
}
# The three steps, as a new player reads them. `$each` runs on every step.
function Step-FirstLaunch([scriptblock]$each) {
  foreach ($step in 'welcome', 'games', 'background') {
    if (-not (Wait-For { Invoke-Page "document.querySelector('.first')?.dataset.step === '$step'" })) { throw "The first launch has no step $step" }
    Wait-Drawn
    & $each $step
    Click '#first-next'
  }
  if (-not (Wait-For { Invoke-Page "document.querySelector('#nav-games') !== null" })) { throw 'The first launch does not end' }
}
