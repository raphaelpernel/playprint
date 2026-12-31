/* eslint-disable -- throwaway mockup, not part of the app */
// The image a player pastes: 1600 x 900, one canvas, the same pixels on screen
// and in the PNG. Also the three looks and the invented covers.
(() => {
  const { hm } = window.Model;
  const NB = "\u00a0";

  // Colours of the card. The app's tokens have none of these pictures' own
  // colours: the list of what is missing is in the report.
  const LOOKS = {
    // The chosen direction: the colours of A, the layout of B.
    f: {
      name: "Final",
      dark: { bg: "#0a2ed0", text: "#ffffff", muted: "#d3deff", accent: "#bfe6ff", neutral: "#b4c8ff", logo: "#ffffff", games: ["#a9f4ff", "#ffbf1f", "#35ff8a", "#c3b9bd"] },
      light: { bg: "#f2f4f7", text: "#101932", muted: "#4a566d", accent: "#0b3fd9", neutral: "#8b9bbd", logo: "#073bf1", games: ["#1453ee", "#c2410c", "#00765a", "#686d79"] },
      style: { lines: 19, start: 4.5, gap: 1.55, swell: 27, grain: 8, wave: 1.1, waves: 7, twist: 0.2, width: 0.52, widthGain: 0.42, core: 1, every: 2, coreAlpha: 0.9, faint: 0.6, fade: 0.03, outer: false },
    },
    a: {
      name: "Sillons",
      dark: { bg: "#0a2ed0", text: "#ffffff", muted: "#d3deff", accent: "#bfe6ff", neutral: "#b4c8ff", logo: "#ffffff", games: ["#8ff0ff", "#ffc233", "#4dffa6", "#e8edff"] },
      light: { bg: "#f2f4f7", text: "#101932", muted: "#4a566d", accent: "#0b3fd9", neutral: "#8b9bbd", logo: "#073bf1", games: ["#1453ee", "#c2410c", "#00765a", "#626e84"] },
      // Many fine lines.
      style: { lines: 24, start: 4.5, gap: 1.0, swell: 30, grain: 9, wave: 1.1, waves: 7, twist: 0.2, width: 0.34, widthGain: 0.4, core: 1, every: 3, coreAlpha: 0.9, faint: 0.58, fade: 0.08, outer: false },
    },
    b: {
      name: "Affiche",
      dark: { bg: "#11151c", text: "#f5f8fc", muted: "#b4c0cf", accent: "#a8d9ff", neutral: "#93a0b8", logo: "#f5f8fc", games: ["#6f9bff", "#ff8a5c", "#55dcac", "#aab5c6"] },
      light: { bg: "#f6f4ef", text: "#14171f", muted: "#545a66", accent: "#0a36d6", neutral: "#a7a89f", logo: "#14171f", games: ["#0a46e4", "#d0400f", "#0a7d5e", "#6d7380"] },
      // Few heavy lines, like a print: the width says the hours.
      style: { lines: 9, start: 5, gap: 2.9, swell: 26, grain: 8, wave: 0, waves: 0, twist: 0, width: 0.55, widthGain: 2.5, core: 1, every: 2, coreAlpha: 0.8, faint: 0.55, fade: 0, outer: true },
    },
    c: {
      name: "Podium",
      dark: { bg: "#090b11", text: "#f6f8ff", muted: "#a6b0c3", accent: "#90caff", neutral: "#7f92be", logo: "#f6f8ff", games: ["#538bff", "#b78aff", "#ff7c8d", "#78859c"] },
      light: { bg: "#ffffff", text: "#101932", muted: "#55617a", accent: "#174fe2", neutral: "#aab5ca", logo: "#174fe2", games: ["#225cf4", "#8442e5", "#d42454", "#6d7a90"] },
      // Rings in pairs of depth: wide spacing, medium weight.
      style: { lines: 18, start: 4, gap: 1.55, swell: 30, grain: 10, wave: 2.2, waves: 3, twist: 0.33, width: 0.34, widthGain: 0.85, core: 1, every: 3, coreAlpha: 0.8, faint: 0.65, fade: 0.15, outer: false },
    },
  };

  /* Invented covers, drawn in a 200 x 300 box. */
  const ART = [
    // Angle Mort: a corridor seen from a corner.
    (c) => {
      c.fillStyle = "#bd3f1a"; c.fillRect(0, 0, 200, 300);
      c.fillStyle = "#1d1b22";
      c.beginPath(); c.moveTo(0, 300); c.lineTo(0, 120); c.lineTo(128, 190); c.lineTo(200, 150); c.lineTo(200, 300); c.fill();
      c.fillStyle = "#f6e7cb";
      c.beginPath(); c.moveTo(128, 190); c.lineTo(128, 96); c.lineTo(152, 84); c.lineTo(152, 177); c.fill();
      c.strokeStyle = "#1d1b22"; c.lineWidth = 3;
      for (let r = 14; r < 60; r += 14) { c.beginPath(); c.arc(60, 108, r, 0, 6.29); c.stroke(); }
    },
    // Les Terres d'Aubier: hills and a low sun.
    (c) => {
      c.fillStyle = "#f2dca2"; c.fillRect(0, 0, 200, 300);
      c.fillStyle = "#e08a3c"; c.beginPath(); c.arc(132, 122, 42, 0, 6.29); c.fill();
      [["#7fa35b", 170, 40], ["#3f7a58", 205, -30], ["#1f4a3d", 248, 24]].forEach(([fill, y, bend]) => {
        c.fillStyle = fill; c.beginPath(); c.moveTo(0, y + bend);
        c.bezierCurveTo(60, y - 40, 130, y + 40, 200, y - bend); c.lineTo(200, 300); c.lineTo(0, 300); c.fill();
      });
    },
    // Cendre Noire: black peaks under a split sun.
    (c) => {
      c.fillStyle = "#2a2233"; c.fillRect(0, 0, 200, 300);
      c.fillStyle = "#e9455f"; c.beginPath(); c.arc(100, 140, 58, 0, 6.29); c.fill();
      c.fillStyle = "#2a2233"; for (let y = 146; y < 200; y += 12) c.fillRect(30, y, 140, 3 + (y - 146) / 12);
      c.fillStyle = "#0e0b12"; c.beginPath(); c.moveTo(0, 300); c.lineTo(0, 232); c.lineTo(52, 176); c.lineTo(84, 228); c.lineTo(132, 158); c.lineTo(200, 244); c.lineTo(200, 300); c.fill();
    },
  ];
  const INK = ["#ffffff", "#173a2e", "#ffffff"];
  const TITLE = [["ANGLE", "MORT"], ["Les Terres", "d’Aubier"], ["Cendre", "Noire"]];

  /* The other games have no drawn cover: one is made from their number. */
  const SHADES = [["#1f3a5f", "#7fb3d5", "#ffffff"], ["#f4e3c1", "#c8553d", "#2a1a14"], ["#14342b", "#7ac29a", "#ffffff"], ["#3b1f2b", "#e8a87c", "#ffffff"], ["#e9ecf5", "#31456a", "#101932"], ["#22223b", "#f2cc8f", "#ffffff"]];
  function generic(c, id, name) {
    const [back, shape, ink] = SHADES[id % SHADES.length];
    c.fillStyle = back; c.fillRect(0, 0, 200, 300);
    c.fillStyle = shape;
    c.beginPath();
    if (id % 4 === 0) c.arc(100, 215, 70, 0, 6.29);
    else if (id % 4 === 1) { c.moveTo(0, 300); c.lineTo(100, 130); c.lineTo(200, 300); }
    else if (id % 4 === 2) { for (let i = 0; i < 4; i++) c.rect(20 + i * 44, 150 + ((id + i * 3) % 4) * 22, 28, 150); }
    else { c.moveTo(0, 190); c.lineTo(200, 120); c.lineTo(200, 200); c.lineTo(0, 270); }
    c.fill();
    c.fillStyle = ink;
    c.textAlign = "left";
    c.textBaseline = "alphabetic";
    wrap(c, name, 168, 26).forEach((line, i) => c.fillText(line, 16, 38 + i * 30, 168));
  }

  const initials = (name) => (name.match(/[\p{L}\p{N}]+/gu) || []).slice(0, 2).map((w) => w[0]).join("").toUpperCase();

  /** A cover, or the initials on a solid tile when covers are off. */
  function cover(ctx, game, x, y, w, h, shown, radius = w * 0.07) {
    ctx.save();
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, radius);
    ctx.clip();
    if (shown) {
      // Cropped from the top, like the app.
      const s = Math.max(w / 200, h / 300);
      ctx.translate(x + (w - 200 * s) / 2, y);
      ctx.scale(s, s);
      if (ART[game.id]) {
        ART[game.id](ctx);
        ctx.fillStyle = INK[game.id];
        ctx.textAlign = "left";
        ctx.textBaseline = "alphabetic";
        ctx.font = "700 28px 'Space Grotesk'";
        TITLE[game.id].forEach((line, i) => ctx.fillText(line, 16, 38 + i * 30));
      } else generic(ctx, game.id, game.name);
    } else {
      ctx.fillStyle = "#263fa8";
      ctx.fillRect(x, y, w, h);
      ctx.fillStyle = "#f6f8ff";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.font = `700 ${w * 0.42}px 'Space Grotesk'`;
      ctx.fillText(initials(game.name), x + w / 2, y + h / 2);
    }
    ctx.restore();
  }

  /** Text that always fits: smaller first, then cut with an ellipsis. */
  function text(ctx, value, x, y, { size, colour, head, max = 1e9, align = "left", bold = true, spacing = 0, min = 0.8 }) {
    const font = (s) => `${bold ? 700 : 400} ${s}px ${head ? "'Space Grotesk'" : "Inter"}`;
    let s = size;
    ctx.letterSpacing = `${spacing * size}px`;
    ctx.font = font(s);
    while (ctx.measureText(value).width > max && s > size * min) ctx.font = font((s -= 2));
    let out = value;
    while (ctx.measureText(out).width > max && out.length > 2) out = out.slice(0, -2).trimEnd() + "…";
    ctx.fillStyle = colour;
    ctx.textAlign = align;
    ctx.textBaseline = "alphabetic";
    ctx.fillText(out, x, y);
    const width = ctx.measureText(out).width;
    ctx.letterSpacing = "0px";
    return width;
  }

  /** At most two lines, cut between words. */
  function wrap(ctx, value, max, size) {
    ctx.font = `700 ${size}px Inter`;
    if (ctx.measureText(value).width <= max) return [value];
    const words = value.split(" ");
    let first = words.shift();
    while (words.length > 1 && ctx.measureText(`${first} ${words[0]}`).width <= max) first += ` ${words.shift()}`;
    return [first, words.join(" ")];
  }

  function brand(ctx, x, y, size, colour, logoColour) {
    ctx.save();
    ctx.translate(x, y);
    ctx.scale(size / 52, size / 52);
    ctx.translate(-5, -5);
    ctx.lineWidth = 6.4;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.strokeStyle = logoColour;
    ctx.stroke(window.Empreinte.LOGO);
    ctx.restore();
    text(ctx, "Playprint", x + size * 1.22, y + size * 0.82, { size: size * 0.86, colour, spacing: -0.05 });
  }

  /** "486" large and "h" smaller, or "6 h 12" for a short period. */
  function total(ctx, minutes, x, y, size, look, max) {
    const h = Math.floor(minutes / 60);
    const m = Math.round(minutes % 60);
    const parts = h >= 100 ? [[`${h}`, 1], ["h", 0.46]] : h ? [[`${h}`, 1], ["h", 0.46], [String(m).padStart(2, "0"), 1]] : [[`${m}`, 1], ["min", 0.4]];
    let s = size;
    const measure = () => parts.reduce((n, [v, k]) => {
      ctx.font = `700 ${s * k}px 'Space Grotesk'`;
      ctx.letterSpacing = `${-0.04 * s * k}px`;
      return n + ctx.measureText(v).width + s * 0.07;
    }, 0);
    while (max && measure() > max && s > 80) s -= 4;
    let at = x;
    for (const [v, k] of parts) {
      at += text(ctx, v, at, y, { size: s * k, colour: k === 1 ? look.text : look.accent, head: true, spacing: -0.04 }) + s * 0.07;
    }
    ctx.letterSpacing = "0px";
    return at - x;
  }

  const gameColour = (look, rank) => look.games[Math.min(rank, look.games.length - 1)];

  function emptyCard(ctx, look, model) {
    brand(ctx, 96, 80, 72, look.text, look.logo);
    const hidden = model.empty === "hidden";
    text(ctx, hidden ? "Aucun jeu à montrer" : "Rien à montrer pour l’instant", 96, 440, { size: 76, colour: look.text, head: true });
    const lines = hidden ? ["Choisis au moins un jeu pour créer ta carte."] : ["Lance un jeu : ta première session", "dessinera ton empreinte."];
    lines.forEach((line, i) => text(ctx, line, 96, 530 + i * 60, { size: 44, colour: look.muted, bold: false, max: 1400 }));
  }

  /** The Contour visual: type on the left, the drawing bleeding off the right. */
  function cardA(ctx, model, look, o) {
    const print = { cx: 1140, cy: 450, scale: 4.95, style: look.style, colours: look, samples: 1100, logoWidth: 4, progress: o.progress };
    window.Empreinte.draw(ctx, model, print);
    // The words stand on plain colour, whatever the drawing does.
    const veil = ctx.createLinearGradient(640, 0, 800, 0);
    veil.addColorStop(0, look.bg);
    veil.addColorStop(1, look.bg + "00");
    ctx.fillStyle = veil;
    ctx.fillRect(0, 0, 800, 900);
    brand(ctx, 90, 70, 76, look.text, look.text);
    if (o.nick) text(ctx, o.nick, 90, 232, { size: 68, colour: look.text, max: 600 });
    total(ctx, model.total, 86, 416, 204, look, 600);
    text(ctx, model.label, 90, 494, { size: 60, colour: look.accent, max: 640, spacing: -0.02 });
    model.top.forEach((game, i) => {
      const y = 540 + i * 114;
      cover(ctx, game, 90, y, 68, 98, o.covers, 8);
      ctx.fillStyle = gameColour(look, i);
      ctx.fillRect(176, y + 4, 8, 90);
      text(ctx, game.name, 204, y + 40, { size: 42, colour: look.text, max: 560 });
      text(ctx, hm(game.minutes), 204, y + 92, { size: 44, colour: look.muted, head: true });
    });
  }

  /** A poster: type first, the drawing as its one picture, games as a table. */
  function cardB(ctx, model, look, o) {
    brand(ctx, 80, 56, 62, look.text, look.text);
    text(ctx, model.label, 80, 222, { size: 92, colour: look.text, head: true, spacing: -0.03, max: 830 });
    if (o.nick) text(ctx, o.nick, 80, 298, { size: 52, colour: look.muted, max: 800 });
    total(ctx, model.total, 68, 566, 300, look, 880);
    window.Empreinte.draw(ctx, model, { cx: 1205, cy: 315, scale: 3.85, style: look.style, colours: look, logoWidth: 5, progress: o.progress });
    ctx.fillStyle = look.text;
    ctx.fillRect(80, 628, 1440, 4);
    model.top.forEach((game, i) => {
      const x = 80 + i * 490;
      cover(ctx, game, x, 668, 108, 180, o.covers, 4);
      ctx.fillStyle = gameColour(look, i);
      ctx.fillRect(x + 126, 672, 56, 14);
      text(ctx, game.name, x + 126, 740, { size: 40, colour: look.text, max: 352, min: 0.85 });
      text(ctx, hm(game.minutes), x + 126, 802, { size: 54, colour: look.text, head: true });
      text(ctx, `${game.share}${NB}%`, x + 126, 850, { size: 40, colour: look.muted, bold: false });
    });
  }

  /** The podium in front, the drawing as its setting. */
  function cardC(ctx, model, look, o) {
    window.Empreinte.draw(ctx, model, { cx: 1225, cy: 440, scale: 4.55, style: look.style, colours: look, logoWidth: 4.4, progress: o.progress });
    brand(ctx, 76, 52, 60, look.text, look.logo);
    text(ctx, o.nick ? `${model.label} · ${o.nick}` : model.label, 76, 186, { size: 48, colour: look.muted, max: 760 });
    total(ctx, model.total, 70, 344, 172, look, 760);
    // Second, first, third: the first one higher.
    const places = [{ x: 76, w: 250, top: 456 }, { x: 350, w: 280, top: 396 }, { x: 654, w: 240, top: 496 }];
    const order = model.top.length === 1 ? [[0, 0]] : model.top.length === 2 ? [[1, 0], [0, 1]] : [[1, 0], [0, 1], [2, 2]];
    for (const [rank, slot] of order) {
      const game = model.top[rank];
      const p = model.top.length === 1 ? { x: 76, w: 270, top: 400 } : places[slot];
      const h = 732 - p.top;
      cover(ctx, game, p.x, p.top, p.w, h, o.covers, 14);
      ctx.fillStyle = gameColour(look, rank);
      ctx.fillRect(p.x, 744, p.w, 10);
      // A long name takes a second line rather than a smaller size.
      const lines = wrap(ctx, game.name, model.top.length === 1 ? 700 : p.w, 36);
      lines.forEach((line, i) => text(ctx, line, p.x, 794 + i * 38, { size: 36, colour: look.text, max: p.w + 16 }));
      text(ctx, hm(game.minutes), p.x, 794 + lines.length * 38 + 8, { size: 40, colour: look.muted, head: true });
    }
  }

  /** The chosen card: the figures large, the drawing top right, the three first
   *  games in a row at the bottom, then what the others add up to. */
  function cardF(ctx, model, look, o) {
    brand(ctx, 80, 56, 62, look.text, look.text);
    text(ctx, model.label, 80, 222, { size: 92, colour: look.text, head: true, spacing: -0.03, max: 830 });
    if (o.nick) text(ctx, o.nick, 80, 298, { size: 52, colour: look.muted, max: 800 });
    total(ctx, model.total, 68, 544, 282, look, 860);
    if (model.since) text(ctx, model.since, 80, 604, { size: 38, colour: look.muted, bold: false, max: 860 });
    window.Empreinte.draw(ctx, model, { cx: 1218, cy: 320, scale: 3.55, style: look.style, colours: look, samples: 1100, logoWidth: 4.6, progress: o.progress, mode: o.mode, seed: true });
    ctx.fillStyle = look.text;
    ctx.fillRect(80, 634, 1440, 3);
    const pitch = model.others ? 430 : 490;
    model.top.forEach((game, i) => {
      const x = 80 + i * pitch;
      cover(ctx, game, x, 660, 148, 216, o.covers, 6);
      const left = x + 168;
      ctx.fillStyle = gameColour(look, i);
      ctx.fillRect(left, 662, 56, 12);
      const lines = wrap(ctx, game.name, pitch - 190, 40);
      lines.forEach((line, n) => text(ctx, line, left, 722 + n * 44, { size: 40, colour: look.text, max: pitch - 182 }));
      const y = 722 + lines.length * 44 + 22;
      text(ctx, hm(game.minutes), left, y, { size: 54, colour: look.text, head: true, max: pitch - 182 });
      text(ctx, percent(game), left, y + 46, { size: 36, colour: look.muted, bold: false });
    });
    if (model.others) {
      const x = 1370;
      const n = model.others.games.length;
      ctx.fillStyle = gameColour(look, 3);
      ctx.fillRect(x, 662, 56, 12);
      text(ctx, `Et ${n} ${n > 1 ? "autres" : "autre"}`, x, 722, { size: 34, colour: look.muted, max: 180 });
      text(ctx, n > 1 ? "jeux" : "jeu", x, 766, { size: 34, colour: look.muted });
      text(ctx, hm(model.others.minutes), x, 832, { size: 46, colour: look.text, head: true, max: 180 });
    }
  }

  const percent = (game) => (game.share ? `${game.share}${NB}%` : `<${NB}1${NB}%`);

  /** A card at the size it is pasted at, halved step by step like a real
   *  resampler: scaling it in one go would show a moiré Discord does not. */
  function shrink(source, width) {
    let current = source;
    while (current.width > width) {
      const next = document.createElement("canvas");
      next.width = Math.max(width, Math.round(current.width / 2));
      next.height = Math.round((next.width * 9) / 16);
      const ctx = next.getContext("2d");
      ctx.imageSmoothingQuality = "high";
      ctx.drawImage(current, 0, 0, next.width, next.height);
      current = next;
    }
    return current;
  }

  /** options: variant, theme, nick (string or ""), covers (bool), progress
   *  (0 to 1, how much of the year the empreinte has drawn). */
  function render(canvas, model, options) {
    canvas.width = 1600;
    canvas.height = 900;
    const ctx = canvas.getContext("2d");
    const look = { ...LOOKS[options.variant][options.theme], style: LOOKS[options.variant].style };
    ctx.fillStyle = look.bg;
    ctx.fillRect(0, 0, 1600, 900);
    if (model.empty) emptyCard(ctx, look, model);
    else ({ f: cardF, a: cardA, b: cardB, c: cardC })[options.variant](ctx, model, look, options);
  }

  const lookOf = (variant, theme) => ({ ...LOOKS[variant][theme], style: LOOKS[variant].style });

  window.Card = { render, cover, lookOf, shrink, percent, LOOKS, initials };
})();
