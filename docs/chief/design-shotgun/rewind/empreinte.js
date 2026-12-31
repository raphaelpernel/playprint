// The empreinte: the Playprint symbol, with contour lines around it that the
// period deforms. Units are those of the 64 x 64 symbol; `scale` makes pixels.
(() => {
  const LOGO = new Path2D(
    "M8 53V17C8 8.1 15.3 4.9 23 9L51 24.4C58.1 28.3 58.1 35.8 51 39.7L27 53C21.8 56 18 53.3 18 47.3V22.3C18 18.5 20.7 18 24.1 19.8L42.6 30C44.5 31.1 44.4 33 42.6 34L31.4 40.2C28.7 41.7 27.6 40.3 27.6 37.8V31.5",
  );
  // The rounded triangle that holds the symbol: circumradius, corner radius,
  // centre in the symbol's own box.
  const RT = 17.7;
  const RHO = 9;
  // Lines are the same triangle grown from its centre: it stays a triangle
  // however far they go. `UNIT` is the distance that doubles it.
  const UNIT = 24;
  const CENTRE = [27.9, 32];
  const TAU = Math.PI * 2;
  const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));

  /** Points of the triangle with the normal to push them along, evenly spread
   *  on the line at `reference` from it. */
  function outline(count) {
    const reference = RHO;
    const corners = [0, 1, 2].map((i) => [RT * Math.cos((i * TAU) / 3), RT * Math.sin((i * TAU) / 3)]);
    const pieces = [];
    for (let i = 0; i < 3; i++) {
      const a = corners[i];
      const b = corners[(i + 1) % 3];
      const out = ((i + 0.5) * TAU) / 3; // normal of the side a to b
      // Arc around corner a, then the side.
      pieces.push({ length: (TAU / 3) * reference, at: (t) => [a[0], a[1], out - TAU / 3 + (t * TAU) / 3] });
      pieces.push({ length: Math.hypot(b[0] - a[0], b[1] - a[1]), at: (t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, out] });
    }
    const whole = pieces.reduce((n, p) => n + p.length, 0);
    const points = [];
    for (let i = 0; i < count; i++) {
      let s = (i / count) * whole;
      let k = 0;
      while (s > pieces[k].length) s -= pieces[k++].length;
      const [x, y, angle] = pieces[k].at(s / pieces[k].length);
      const nx = Math.cos(angle);
      const ny = Math.sin(angle);
      // Where the point stands on the clock: 0 at the top, clockwise.
      const clock = ((Math.atan2(y + ny * reference, x + nx * reference) + Math.PI / 2 + TAU) % TAU) / TAU;
      points.push({ x: x + nx * reference, y: y + ny * reference, clock });
    }
    return points;
  }

  /** Periodic Gaussian over zones: neighbours flow into each other. */
  function smooth(values, clock, sigma) {
    const n = values.length;
    const z = clock * n - 0.5;
    let sum = 0;
    let weight = 0;
    const reach = Math.ceil(sigma * 3) + 1;
    for (let k = Math.floor(z) - reach; k <= Math.floor(z) + reach + 1; k++) {
      const w = Math.exp(-((z - k) ** 2) / (2 * sigma * sigma));
      sum += w * values[((k % n) + n) % n];
      weight += w;
    }
    return sum / weight;
  }

  /** What each point of the outline shows: swell, presence, ripple, colour. */
  function field(points, model, { progress = 1, focus = null }, colours) {
    const n = model.zones.length;
    const shown = model.zones.map((_, i) => clamp(progress * n - i));
    const level = model.zones.map((z, i) => (z.minutes ? Math.max(0.34, (z.minutes / model.full) ** 1.5) * shown[i] : 0));
    const there = model.zones.map((z, i) => (z.minutes ? shown[i] : 0));
    const games = model.games.length;
    const share = Array.from({ length: games }, (_, g) => model.zones.map((z, i) => (z.top === g ? shown[i] : 0)));
    const sigma = n > 20 ? 0.75 : n === 7 ? 0.34 : 0.4;
    let ripple = null;
    if (model.weeks) {
      const top = Math.max(1, ...model.weeks);
      ripple = model.weeks.map((m) => m / top);
    }
    return points.map((p) => {
      const v = smooth(level, p.clock, sigma);
      const presence = smooth(there, p.clock, sigma * 0.8);
      // Weeks around their own month: the fine grain of a year.
      const grain = ripple ? (smooth(ripple, p.clock, 0.55) - smooth(ripple, p.clock, 2.4)) * clamp(presence * 1.4) : 0;
      let r = 0;
      let g = 0;
      let b = 0;
      let weight = 0;
      for (let i = 0; i < games; i++) {
        const w = smooth(share[i], p.clock, sigma * 1.15) ** 2;
        const c = colours.games[Math.min(i, colours.games.length - 1)];
        r += w * c[0];
        g += w * c[1];
        b += w * c[2];
        weight += w;
      }
      const colour = weight > 1e-6 ? [r / weight, g / weight, b / weight] : colours.neutral;
      let dim = 1;
      if (focus?.game != null) dim = 0.14 + 0.86 * smooth(share[focus.game] ?? there.map(() => 0), p.clock, 0.25);
      if (focus?.zone != null) dim = 0.09 + 0.91 * smooth(there.map((_, i) => (i === focus.zone ? 1 : 0)), p.clock, model.zones.length > 20 ? 0.9 : 0.34) ** 0.5;
      return { v, presence, grain, colour, dim };
    });
  }

  const mix = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
  const css = (c) => `rgb(${c[0] | 0},${c[1] | 0},${c[2] | 0})`;
  const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));

  /** How much line `k` has grown. Grows with `k`: no crossing. */
  function growth(style, k, t, f) {
    const { gap, swell, grain = 0, wave = 0, start } = style;
    const d =
      start + k * gap * (0.62 + 0.38 * f.v) + f.v * swell * t ** 1.15 +
      f.grain * grain * t ** 1.6 + f.v * wave * t * Math.sin(f.clock * TAU * style.waves + k * style.twist);
    return 1 + d / UNIT;
  }

  /** The farthest a full period may reach from the centre, to size a drawing. */
  const reach = (style) => (RT + RHO) * (1 + (style.start + style.lines * style.gap + style.swell + (style.grain || 0) * 0.5 + (style.wave || 0)) / UNIT);

  /**
   * options: cx, cy (centre of the triangle, px), scale (px per unit), style,
   * colours { bg, neutral, logo, games[] } as hex, progress, focus, logo.
   */
  function draw(ctx, model, options) {
    const { cx, cy, scale, style } = options;
    const colours = {
      bg: hex(options.colours.bg),
      neutral: hex(options.colours.neutral),
      games: options.colours.games.map(hex),
    };
    const points = outline(options.samples || 720);
    const values = field(points, model, options, colours);
    points.forEach((p, i) => (values[i].clock = p.clock));

    ctx.save();
    ctx.lineCap = "butt";
    ctx.lineJoin = "round";
    for (let k = style.lines - 1; k >= 0; k--) {
      const t = k / Math.max(1, style.lines - 1);
      // The first lines always show: an empty period still reads as the symbol.
      const core = clamp(1 - (k - style.core) / 5);
      let key = "";
      let previous = null;
      for (let i = 0; i <= points.length; i++) {
        const j = i % points.length;
        const p = points[j];
        const f = values[j];
        const m = growth(style, k, t, f) * scale;
        const xy = [cx + p.x * m, cy + p.y * m];
        // Without play: the first lines, then one in `every`, pale. The symbol
        // stays, the period stays quiet.
        const rest = k <= style.core ? style.coreAlpha : k % style.every === 0 ? style.faint : 0;
        const here = clamp(f.presence * 1.15);
        const alpha = (rest + (1 - rest) * here) * f.dim * (1 - style.fade * t * (1 - f.v));
        const tone = mix(colours.neutral, f.colour, clamp(f.presence * 1.3));
        const colour = mix(colours.bg, tone, clamp(alpha)).map((c) => Math.round(c / 6) * 6);
        const width = Math.round((style.width + style.widthGain * f.v * (style.outer ? t : 1)) * (options.focus?.zone != null ? 0.7 + f.dim : 1) * scale * 4) / 4;
        const next = `${css(colour)}|${width}`;
        if (next !== key) {
          if (key) {
            ctx.lineTo(...xy);
            ctx.stroke();
          }
          key = next;
          ctx.beginPath();
          ctx.strokeStyle = css(colour);
          ctx.lineWidth = width;
          ctx.moveTo(...(previous || xy));
        }
        ctx.lineTo(...xy);
        previous = xy;
      }
      ctx.stroke();
    }
    if (options.logo !== false) {
      const s = scale * (options.logoScale || 0.86);
      ctx.translate(cx - CENTRE[0] * s, cy - CENTRE[1] * s);
      ctx.scale(s, s);
      ctx.lineCap = "round";
      ctx.lineWidth = options.logoWidth || 4.6;
      ctx.strokeStyle = options.colours.logo;
      ctx.stroke(LOGO);
    }
    ctx.restore();
  }

  /** Names of the zones around the drawing; a month shows one day in five. */
  function labels(ctx, model, options) {
    const { cx, cy, scale, style } = options;
    const points = outline(360);
    const values = field(points, model, { progress: 1 }, { games: [[0, 0, 0]], neutral: [0, 0, 0] });
    points.forEach((p, i) => (values[i].clock = p.clock));
    const n = model.zones.length;
    ctx.save();
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.font = `${options.size || 14}px Inter`;
    model.zones.forEach((zone, z) => {
      if (n > 20 && z % 5 !== 0) return;
      const clock = (z + 0.5) / n;
      let best = 0;
      points.forEach((p, i) => {
        if (Math.abs(p.clock - clock) < Math.abs(points[best].clock - clock)) best = i;
      });
      const p = points[best];
      const m = growth(style, style.lines - 1, 1, values[best]);
      const out = (options.pad || 5) / Math.hypot(p.x, p.y);
      ctx.fillStyle = z === options.active ? options.strong : options.muted;
      // Words lean away from the drawing.
      const side = p.x / Math.hypot(p.x, p.y);
      ctx.textAlign = side > 0.35 ? "left" : side < -0.35 ? "right" : "center";
      ctx.fillText(zone.short, cx + p.x * (m + out) * scale, cy + p.y * (m + out) * scale);
    });
    ctx.restore();
  }

  window.Empreinte = { draw, labels, reach, LOGO };
})();
