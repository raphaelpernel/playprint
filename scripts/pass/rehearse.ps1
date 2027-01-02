# Runs the steps the pass does inside the page on the preview page, with invented
# data, in an Edge without a window: neither the app nor the foreground is needed.
# About half a minute.
param([int]$Port = 9444, [int]$Web = 1431)
. "$PSScriptRoot\..\harness.ps1"
. "$PSScriptRoot\page.ps1"
. "$PSScriptRoot\counting.ps1"

$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$place = "$env:TEMP\playprint-rehearse-$PID"
$edge = @("${env:ProgramFiles(x86)}", $env:ProgramFiles | ForEach-Object { "$_\Microsoft\Edge\Application\msedge.exe" } | Where-Object { Test-Path $_ })[0]
function Open-State([string]$address) {
  [void](Invoke-Page "void (location.href = 'http://localhost:$Web/preview.html?bar=off&$address')")
  if (-not (Wait-For { Invoke-Page "location.search.includes('$address') && document.querySelector('h1') !== null" } 15)) { throw "Nothing for $address" }
}

# In a frame of this size: the digits that change or stand in columns all have
# one width, in the font they really use, and a hyphen in the text keeps its own.
# Answers what was seen, or what is wrong.
function Test-Digits([string]$address, [int]$width, [int]$height, [string]$selectors) {
  Invoke-Page @"
(async () => {
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;inset:0;border:0;width:${width}px;height:${height}px';
  frame.src = '/preview.html?bar=off&$address';
  document.body.append(frame);
  const rest = () => new Promise((done) => setTimeout(done, 50));
  const all = (selector) => [...frame.contentDocument.querySelectorAll(selector)];
  const selectors = '$selectors'.split('|');
  for (let i = 0; i < 100 && !selectors.every((one) => one.startsWith('.bubble') || all(one).length); i++) await rest();
  // The bubble of a bar, as when the mouse is on it.
  const bar = all('.bar').find((one) => one.querySelector('.stack'));
  if (bar) bar.dispatchEvent(new frame.contentWindow.PointerEvent('pointerover', { bubbles: true }));
  await rest();
  await frame.contentDocument.fonts.ready;
  const wide = (like, text) => {
    const one = frame.contentDocument.createElement('span');
    one.style.cssText = 'position:absolute;white-space:pre';
    one.textContent = text;
    like.append(one);
    const width = one.getBoundingClientRect().width;
    one.remove();
    return width;
  };
  const wrong = [];
  for (const selector of selectors) {
    const found = all(selector);
    if (!found.length) wrong.push(selector + ' is missing');
    for (const one of found) {
      const set = frame.contentWindow.getComputedStyle(one).fontVariantNumeric;
      const widths = ['11:11:11', '00:00:00', '47:47:47'].map((text) => wide(one, text));
      if (set !== 'tabular-nums' || Math.max(...widths) - Math.min(...widths) > 0.1) {
        wrong.push(selector + ' ' + set + ' ' + widths.map((w) => w.toFixed(1)).join('/'));
        break;
      }
    }
  }
  const words = all('p, h1, h2, button, .cut, .legend').filter((one) => !one.closest('.history table') && !one.matches('$selectors'.replaceAll('|', ',')));
  for (const one of words) {
    const now = wide(one, '-');
    one.style.fontVariantNumeric = 'normal';
    if (Math.abs(now - wide(one, '-')) > 0.1) wrong.push('hyphen in ' + (one.className || one.tagName));
    one.style.fontVariantNumeric = '';
  }
  frame.remove();
  return { ok: wrong.length === 0 && words.length > 0, said: wrong.length ? wrong.join(', ') : selectors.length + ' kinds of digits, ' + words.length + ' texts' };
})()
"@
}

# The job ends both, whatever happens here.
[Own]::Begin()
$env:PLAYPRINT_PAGE_ORIGIN = "http://localhost:$Web"
try {
  $quiet = @{ NoNewWindow = $true; PassThru = $true }
  New-Item -ItemType Directory $place | Out-Null
  [void](Start-Process node "`"$root\node_modules\vite\bin\vite.js`" --port $Web --strictPort" -WorkingDirectory $root -RedirectStandardOutput "$place\vite.txt" -RedirectStandardError "$place\vite-errors.txt" @quiet)
  if (-not (Wait-For { try { (Invoke-WebRequest "http://localhost:$Web/preview.html" -UseBasicParsing).StatusCode -eq 200 } catch { $false } } 20)) { throw 'No preview server' }
  [void](Start-Process $edge "--headless=new --remote-debugging-port=$Port --user-data-dir=`"$place\edge`" --no-first-run --window-size=1280,800 http://localhost:$Web/preview.html" -RedirectStandardError "$place\edge.txt" @quiet)

  Open-State 'state=playing&theme=light'
  foreach ($screen in 'overview', 'games', 'settings') { Open-Screen $screen; Check "Screen $screen, nothing too wide" (Test-Fits) }
  foreach ($theme in 'dark', 'light') { Set-AppTheme $theme; Check "Theme $theme" ((Invoke-App 'settings').theme -eq $theme) }
  Open-Screen 'games'
  $pictures = Wait-Pictures
  Check 'Pictures are counted' ($pictures.seen -gt 0 -and $pictures.drawn -eq $pictures.seen) "$($pictures.drawn) of $($pictures.seen)"
  Open-Screen 'overview'
  $first = Get-Timer; [Guard]::Rest(2200); $second = Get-Timer
  Check 'The timer is read' ($first -gt 0 -and $second -gt $first) "$first then $second"

  $overview = Get-Overview
  $one = ($overview.games | Where-Object { $_.sessions -gt 1 -and -not $_.ignored -and $_.id -ne $overview.recent[0].gameId } | Select-Object -First 1).id
  $before = Get-Totals $one
  Check 'Totals are read, and the screens agree' ($before.game -gt 0 -and $before.game -eq $before.history -and $before.week -eq $before.bars -and ($before.page -replace '\s') -eq ($before.card -replace '\s')) (Write-Totals $before)
  Open-Game $one
  Request-Deletion
  Click '#delete'
  $sessions = ($overview.games | Where-Object id -eq $one).sessions
  Check 'A session is deleted' ([bool](Wait-For { ((Get-Overview).games | Where-Object id -eq $one).sessions -eq $sessions - 1 }))
  $after = Get-Totals $one
  Check 'The totals went down' ($after.game -lt $before.game -and $after.game -eq $after.history) (Write-Totals $after)
  Open-Screen 'overview'
  Click '#pause'
  Check 'The pause is asked' ([bool](Wait-For { (Get-Overview).paused }))
  Open-Screen 'settings'
  Click '#startup'
  Check 'The start with Windows is asked' ([bool](Wait-For { (Invoke-App 'startup') -eq 'on' }))

  # The smallest window, with a session that is too short to count.
  Open-State 'state=playing&screen=game&game=0'
  [void](Invoke-Page "void (document.body.style.width = '1024px')")
  [void](Wait-For { Invoke-Page "document.querySelector('.uncounted') !== null" })
  Check 'A short session is written beside its button, not under it' ((Invoke-Page "document.querySelector('.uncounted') !== null") -and (Test-Fits))

  $digits = [ordered]@{
    'state=playing&screen=overview' = '.bubble li > :last-child|.tracking-time|.total|.counts|.columns .section-top p|.scale span|.bar-value|.bar-names|.rank-number|.rank-text > :not(.cut)'
    'state=playing&screen=games' = '.tracking-time|.card-timer|.card-bottom b'
    'state=playing&screen=game&game=0' = '.tracking-time|.figures dd|.history td|.history-foot p'
    'state=playing&screen=game' = '.tracking-time|.band-time|.figures dd|.history td|.history-foot p'
    'state=welcomeGames' = '.found-top > p'
  }
  foreach ($theme in 'dark', 'light') {
    foreach ($size in @((1280, 800), (1024, 680))) {
      foreach ($screen in $digits.Keys) {
        $seen = Test-Digits "$screen&theme=$theme" $size[0] $size[1] $digits[$screen]
        Check "Digits and hyphens, $screen, $theme, $($size -join ' x ')" $seen.ok $seen.said
      }
    }
  }

  Open-State 'state=welcome&theme=dark'
  $script:steps = @()
  Step-FirstLaunch { param($step) $script:steps += $step }
  Check 'The first launch goes to its end' (($steps -join ' ') -eq 'welcome games background' -and (Get-Overview).active)
  foreach ($what in '.window-bar .drag', '.window-bar .close', '.window-bar button:nth-of-type(2)') {
    Check "The window bar has $what" (Invoke-Page "document.querySelector('$what') !== null")
  }

  # A command of the app that never ends: said at once, with what still answers.
  $env:PLAYPRINT_PAGE_PATIENCE_MS = '500'
  $said = try { Invoke-Page 'new Promise(() => {})' } catch { "$_" } finally { $env:PLAYPRINT_PAGE_PATIENCE_MS = $null }
  Check 'A page that never answers is reported' ($said -match 'port: 200, page: complete visible') $said
} finally {
  [void][Own]::Close()
  Start-Sleep -Milliseconds 500
  Remove-Item -Recurse -Force $place -ErrorAction SilentlyContinue
}
"`n$failures failure(s)"
exit $failures
