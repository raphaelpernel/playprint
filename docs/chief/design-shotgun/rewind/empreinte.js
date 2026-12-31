/* eslint-disable -- throwaway mockup, not part of the app */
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

  /** What each point of the outline shows: swell, presence, ripple, colour.
   *  Games come in four groups: the first three, then all the others. In
   *  "shared" mode a month shares its lines between them; otherwise it takes the
   *  colour of its dominant one. */
  function field(points, model, { progress = 1, focus = null, mode = "top", seed = false, style }, colours) {
    const n = model.zones.length;
    const seeded = seed && model.seed;
    const shown = model.zones.map((_, i) => clamp(progress * n - i));
    const level = model.zones.map((z, i) => {
      // Seeded: the one month played stands out, the others are an even base.
      if (seeded) return z.minutes ? 0.3 + 0.7 * shown[i] : 0.3;
      return z.minutes ? Math.max(0.34, (z.minutes / model.full) ** 1.5) * shown[i] : 0;
    });
    const there = model.zones.map((z, i) => (z.minutes ? shown[i] : 0));
    const sigma = seeded ? 0.55 : n > 20 ? 0.75 : n === 7 ? 0.34 : 0.4;
    const share = [0, 1, 2, 3].map((g) => model.zones.map((z, i) => (z.top >= 0 && Math.min(z.top, 3) === g ? shown[i] : 0)));
    const part = [0, 1, 2, 3].map((g) => model.zones.map((z, i) => (z.minutes ? (z.groups[g] / z.minutes) * shown[i] : 0)));
    // The focused game: the months it was played in, and its place in them.
    const game = focus?.game;
    let played = null;
    let from = null;
    let to = null;
    if (game != null) {
      played = model.zones.map((z, i) => (z.by[game] ? shown[i] : 0));
      from = model.zones.map((z, i) => (z.by[game] ? (z.by.slice(0, game).reduce((a, b) => a + b, 0) / z.minutes) * shown[i] : 0));
      to = model.zones.map((z, i) => (z.by[game] ? (z.by.slice(0, game + 1).reduce((a, b) => a + b, 0) / z.minutes) * shown[i] : 0));
    }
    let ripple = null;
    if (model.weeks && !seeded) {
      const top = Math.max(1, ...model.weeks);
      ripple = model.weeks.map((m) => m / top);
    }
    return points.map((p) => {
      const v = smooth(level, p.clock, sigma);
      const presence = smooth(there, p.clock, sigma * 0.8);
      // Weeks around their own month: the fine grain of a year.
      const grain = ripple ? (smooth(ripple, p.clock, 0.55) - smooth(ripple, p.clock, 2.4)) * clamp(presence * 1.4) : 0;
      let colour = colours.neutral;
      let bounds = null;
      if (mode === "shared") {
        const w = part.map((values) => smooth(values, p.clock, sigma * 0.9));
        const whole = w[0] + w[1] + w[2] + w[3];
        if (whole > 1e-4) {
          let at = 0;
          bounds = [0, ...w.map((x) => (at += x / whole))];
        }
      } else {
        let r = 0;
        let g = 0;
        let b = 0;
        let weight = 0;
        for (let i = 0; i < 4; i++) {
          const w = smooth(share[i], p.clock, sigma * 1.15) ** 2;
          const c = colours.games[Math.min(i, colours.games.length - 1)];
          r += w * c[0];
          g += w * c[1];
          b += w * c[2];
          weight += w;
        }
        if (weight > 1e-6) colour = [r / weight, g / weight, b / weight];
      }
      let dim = 1;
      let spot = null;
      if (game != null) {
        const here = smooth(played, p.clock, 0.25);
        if (mode === "shared") {
          const a = here > 1e-4 ? smooth(from, p.clock, 0.25) / here : 0;
          const b = here > 1e-4 ? smooth(to, p.clock, 0.25) / here : 0;
          // Never thinner than a line and a half, however small the game.
          const half = Math.max(b - a, 1.5 / style.lines) / 2;
          const mid = clamp((a + b) / 2, half, 1 - half);
          spot = { a: mid - half, b: mid + half, here: clamp(here) };
        } else dim = 0.14 + 0.86 * clamp(here);
      }
      if (focus?.zone != null) dim = 0.09 + 0.91 * smooth(there.map((_, i) => (i === focus.zone ? 1 : 0)), p.clock, n > 20 ? 0.9 : 0.34) ** 0.5;
      return { v, presence, grain, colour, bounds, dim, spot, seeded };
    });
  }

  /** The colour of line `k` of `lines`: the games whose share it falls in. */
  function shared(f, k, lines, colours) {
    if (!f.bounds) return colours.neutral;
    const out = [0, 0, 0];
    let weight = 0;
    for (let g = 0; g < 4; g++) {
      const overlap = Math.max(0, Math.min(f.bounds[g + 1], (k + 1) / lines) - Math.max(f.bounds[g], k / lines)) * lines;
      const w = overlap ** 3;
      const c = colours.games[Math.min(g, colours.games.length - 1)];
      out[0] += w * c[0];
      out[1] += w * c[1];
      out[2] += w * c[2];
      weight += w;
    }
    return weight > 1e-6 ? out.map((x) => x / weight) : colours.neutral;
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
    const spotColour = options.focus?.game != null ? (options.focus.game < 3 ? colours.games[options.focus.game] : hex(options.colours.logo)) : null;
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
        // stays, the period stays quiet. Seeded, that base is plain to see.
        const rest = f.seeded
          ? k <= style.core ? 1 : k % 2 === 0 ? 0.85 : 0
          : k <= style.core ? style.coreAlpha : k % style.every === 0 ? style.faint : 0;
        const here = clamp(f.presence * (f.seeded ? 1.6 : 1.15));
        let alpha = (rest + (1 - rest) * here) * f.dim * (1 - style.fade * t * (1 - f.v));
        let tone = options.mode === "shared" ? shared(f, k, style.lines, colours) : f.colour;
        let thick = 1;
        if (f.spot) {
          const lit = f.spot.here * clamp((Math.min(f.spot.b, (k + 1) / style.lines) - Math.max(f.spot.a, k / style.lines)) * style.lines * 1.6);
          alpha = 0.16 * alpha + 0.84 * lit;
          if (lit > 0.5) tone = spotColour;
          thick += lit * 0.8;
        } else if (spotColour && options.focus.game >= 3 && f.dim > 0.6) tone = spotColour;
        if (!f.spot) tone = mix(colours.neutral, tone, clamp(f.presence * 1.3));
        const colour = mix(colours.bg, tone, clamp(alpha)).map((c) => Math.round(c / 6) * 6);
        const width = Math.round((style.width + style.widthGain * f.v * (style.outer ? t : 1)) * thick * (options.focus?.zone != null ? 0.7 + f.dim : 1) * scale * 4) / 4;
        // What is left to fill is drawn in dashes.
        if (f.seeded && k > style.core && f.presence < 0.2 && (j + ((k * k * 7) % 18)) % 18 >= 12) {
          if (key) ctx.stroke();
          key = "";
          previous = xy;
          continue;
        }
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
    const values = field(points, model, { style, seed: options.seed }, { games: [[0, 0, 0]], neutral: [0, 0, 0] });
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
      const active = options.active instanceof Set ? options.active.has(z) : z === options.active;
      ctx.fillStyle = active ? options.strong : options.muted;
      ctx.font = `${active ? 700 : 400} ${options.size || 14}px Inter`;
      // Words lean away from the drawing.
      const side = p.x / Math.hypot(p.x, p.y);
      ctx.textAlign = side > 0.35 ? "left" : side < -0.35 ? "right" : "center";
      ctx.fillText(zone.short, cx + p.x * (m + out) * scale, cy + p.y * (m + out) * scale);
    });
    ctx.restore();
  }

  window.Empreinte = { draw, labels, reach, LOGO };
})();
