/* eslint-disable -- throwaway mockup, not part of the app */
// Screens: the three rewinds, the card alone, the share screen, and the panel
// of the mockup. Every setting is in the address.
(() => {
  const { hm } = window.Model;
  const E = window.Empreinte;
  const C = window.Card;

  const STEPS = ["year", "podium", "fact", "print"];
  const SETTINGS = {
    v: ["Variante", [["f", "Final"], ["a", "A · Sillons"], ["b", "B · Affiche"], ["c", "C · Podium"]]],
    view: ["Vue", [["year", "1 · Ton année"], ["podium", "2 · Ton podium"], ["fact", "3 · Ton anecdote"], ["print", "4 · Ton empreinte"], ["card", "Carte seule"], ["share", "Écran Partage"]]],
    theme: ["Thème", [["dark", "Sombre"], ["light", "Clair"]]],
    win: ["Fenêtre", [["1280", "1280 × 800"], ["1024", "1024 × 680"], ["2560", "2560 × 1080"]]],
    period: ["Période", [["year", "Année"], ["month", "Mois"], ["week", "7 jours"]]],
    year: ["Année", [["2026", "2026"], ["2025", "2025"]]],
    data: ["Données", [["12", "12 jeux"], ["40", "40 jeux"], ["90", "Un jeu à 90 %"], ["full", "3 jeux"], ["two", "Deux jours joués"], ["one", "Un seul jeu"], ["crush", "Un jeu écrase"], ["even", "Trois à égalité"], ["none", "Aucune donnée"]]],
    colors: ["Couleurs", [["shared", "Partagées"], ["top", "Jeu dominant"]]],
    covers: ["Jaquettes", [["on", "Oui"], ["off", "Initiales"]]],
    nick: ["Pseudo", [["on", "Oui"], ["off", "Non"]]],
    hide: ["Jeu masqué", [["", "Aucun"], ["0", "Angle Mort"], ["1", "Les Terres d’Aubier"], ["2", "Cendre Noire"], ["3", "Vallée des Phares"], ["0,1,2", "Les trois premiers"], ["all", "Tous"]]],
    size: ["Carte seule", [["1600", "1600 px"], ["400", "400 px"]]],
    motion: ["Animations", [["on", "Oui"], ["off", "Non"]]],
  };
  const SIZES = { 1280: [1280, 800], 1024: [1024, 680], 2560: [2560, 1080] };

  const query = new URLSearchParams(location.search);
  const S = {};
  for (const [key, [, options]] of Object.entries(SETTINGS)) {
    const asked = query.get(key);
    S[key] = asked !== null && (key === "hide" || options.some(([v]) => v === asked)) ? asked : options[0][0];
  }
  let nickname = window.DATA.nickname;
  let model;
  let frame = 0;
  let toast = 0;

  const root = document.getElementById("root");
  const hidden = () => (S.hide === "all" ? window.DATA.games.map((_, i) => i) : S.hide.split(",").filter(Boolean).map(Number));
  // Only the chosen direction shares its colours: A, B and C stay as they were.
  const mode = () => (S.v === "f" ? S.colors : "top");
  const still = () => S.motion === "off" || matchMedia("(prefers-reduced-motion: reduce)").matches;
  const cardOptions = () => ({ variant: S.v, mode: mode(), theme: S.theme, covers: S.covers === "on", nick: S.nick === "on" ? nickname.trim() : "" });
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
  const many = (n, one, more) => `${n}\u00a0${n > 1 ? more : one}`;

  function set(changes, push = true) {
    Object.assign(S, changes);
    if (push) {
      const next = new URLSearchParams();
      for (const k of Object.keys(SETTINGS)) if (S[k] !== SETTINGS[k][1][0][0]) next.set(k, S[k]);
      if (query.get("panel")) next.set("panel", query.get("panel"));
      history.replaceState(null, "", "?" + next);
    }
    render();
  }

  /* ---------- helpers ---------- */

  function el(html) {
    const t = document.createElement("template");
    t.innerHTML = html.trim();
    return t.content.firstElementChild;
  }

  function cardCanvas() {
    const canvas = document.createElement("canvas");
    C.render(canvas, model, cardOptions());
    canvas.setAttribute("role", "img");
    canvas.setAttribute("aria-label", cardAlt());
    return canvas;
  }

  const cardAlt = () =>
    model.empty ? "Carte vide" : `Carte ${model.label} : ${hm(model.total)}. ${model.top.map((g) => `${g.name}, ${hm(g.minutes)}`).join(" ; ")}.`;

  function coverCanvas(game, width) {
    const canvas = document.createElement("canvas");
    const ratio = 2;
    canvas.className = "cover";
    canvas.width = width * ratio;
    canvas.height = width * 1.5 * ratio;
    canvas.style.width = `${width}px`;
    canvas.style.height = `${width * 1.5}px`;
    C.cover(canvas.getContext("2d"), game, 0, 0, canvas.width, canvas.height, S.covers === "on");
    canvas.setAttribute("aria-hidden", "true");
    return canvas;
  }

  const bigNumber = (minutes, cls) => {
    const m = Math.round(minutes);
    const h = Math.floor(m / 60);
    const body = h >= 100 ? `${h}<small>h</small>` : h ? `${h}<small>h</small>${String(m % 60).padStart(2, "0")}` : `${m}<small>min</small>`;
    return `<div class="num ${cls}">${body}</div>`;
  };

  /** Runs `paint(progress)` from 0 to 1. Any new screen stops it. */
  function animate(duration, paint) {
    cancelAnimationFrame(frame);
    if (still()) return paint(1);
    let start;
    paint(0);
    const tick = (now) => {
      start ??= now;
      const t = Math.min(1, (now - start) / duration);
      paint(t * t * (3 - 2 * t));
      if (t < 1) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
  }

  const TITLES = {
    year: () => ({ year: "Ton année", month: "Ton mois", week: "Tes 7 jours" })[S.period],
    podium: () => (model.top.length === 1 ? "Ton jeu" : "Ton podium"),
    fact: () => "Ton anecdote",
    print: () => "Ton empreinte",
  };
  const steps = () => STEPS.filter((s) => s !== "fact" || model.fact);
  const counts = () => `${many(model.daysPlayed, "jour joué", "jours joués")} · ${many(model.games.length, "jeu", "jeux")}`;
  const when = () => (S.period === "year" ? `en ${model.year}` : S.period === "month" ? `de décembre ${model.year}` : `· ${model.label}`);

  function go(delta) {
    const list = steps();
    const at = list.indexOf(S.view);
    const next = list[at + delta];
    if (next) set({ view: next });
    else if (delta > 0) set({ view: "share" });
  }

  /* ---------- Rewind ---------- */

  function bar() {
    const list = steps();
    const node = el(`<header class="bar">
      <div class="steps" role="group" aria-label="Étapes">${list.map((s, i) => `<button type="button" data-view="${s}" aria-label="${i + 1} : ${TITLES[s]()}" ${s === S.view ? 'aria-current="step"' : ""}><i></i></button>`).join("")}</div>
      <span class="space"></span>
      <select aria-label="Année">${["2026", "2025"].map((y) => `<option ${y === S.year ? "selected" : ""}>${y}</option>`).join("")}</select>
      ${S.view === "print" ? "" : '<button type="button" class="ghost" data-view="print">Voir ma carte</button>'}
      <button type="button" class="ghost" data-view="share">Fermer</button>
    </header>`);
    node.querySelector("select").addEventListener("change", (e) => set({ year: e.target.value, period: "year" }));
    return node;
  }

  const foot = () => {
    const list = steps();
    const at = list.indexOf(S.view);
    return el(`<footer class="foot">
      ${at > 0 ? '<button type="button" class="ghost" data-go="-1">Précédent</button>' : "<span></span>"}
      <span class="hint">${!model.fact ? "Pas assez de jours joués pour une anecdote : vue passée." : "Flèches ou clic pour avancer"}</span>
      <button type="button" class="solid" data-go="1">${S.view === "print" ? "Partager" : "Suivant"}</button>
    </footer>`);
  };

  function finalCard() {
    const node = el(`<div class="final"><div class="row rise"></div></div>`);
    const canvas = cardCanvas();
    canvas.classList.add("rise");
    node.prepend(canvas);
    node.querySelector(".row").innerHTML = `<button type="button" class="ghost" data-view="card">Voir la carte seule</button>`;
    return node;
  }

  /* A: one drawing that stays, grows, then points at what is said. */
  function sceneA(stage, look, rect) {
    const canvas = el('<canvas class="field-canvas" aria-hidden="true"></canvas>');
    const ratio = 1.5;
    canvas.width = rect.w * ratio;
    canvas.height = rect.h * ratio;
    const words = el('<div class="words"></div>');
    stage.append(canvas, el('<div class="veil"></div>'), words);
    const ctx = canvas.getContext("2d");
    const limit = Math.min((rect.h - 150) / 2, rect.w * 0.29);
    const print = { cx: rect.w * 0.69 * ratio, cy: rect.h * 0.5 * ratio, scale: (limit / E.reach(look.style)) * 1.08 * ratio, style: look.style, colours: look, mode: mode(), seed: S.v === "f" };
    let focus = null;
    const paint = (progress) => {
      ctx.fillStyle = look.bg;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      E.draw(ctx, model, { ...print, progress, focus });
      const n = model.zones.length;
      const active =
        focus?.game != null
          ? new Set(model.zones.flatMap((z, i) => (z.by[focus.game] ? [i] : [])))
          : focus?.zone ?? (progress < 1 ? Math.min(n - 1, Math.floor(progress * n)) : -1);
      E.labels(ctx, model, { ...print, muted: look.muted, strong: look.text, active, size: 14 * ratio, pad: 5 });
    };

    if (S.view === "year") {
      words.innerHTML = `<p class="kicker rise">${TITLES.year()} · ${esc(model.label)}</p>
        <div class="rise">${bigNumber(model.total, "")}</div>
        <h1 class="rise">${counts().replace(" · ", "<br>")}</h1>
        <p class="line rise">${model.seed && S.v === "f" ? `${model.since}. Le reste du dessin attend tes prochaines parties.` : model.since || (mode() === "shared" ? "Le dessin se remplit dans l’ordre : les lignes gonflent avec tes heures, et chaque mois les partage entre tes jeux." : "Le dessin se remplit dans l’ordre : les lignes gonflent avec tes heures, leur couleur dit le jeu.")}</p>`;
      animate(1400, paint);
    } else if (S.view === "podium") {
      words.innerHTML = `<h1 class="rise">${TITLES.podium()}</h1><div class="podium-list rise"></div>
        <p class="line rise hint-line">Choisis un jeu pour voir quand tu y as joué.</p>`;
      const list = words.querySelector(".podium-list");
      let kept = null;
      const show = (game) => {
        focus = game == null ? null : { game };
        cancelAnimationFrame(frame);
        paint(1);
      };
      const choice = (row, game) => {
        row.setAttribute("aria-pressed", "false");
        row.addEventListener("pointerenter", () => show(game));
        row.addEventListener("pointerleave", () => show(kept));
        row.addEventListener("click", () => {
          kept = kept === game ? null : game;
          words.querySelectorAll("[aria-pressed]").forEach((b) => b.setAttribute("aria-pressed", "false"));
          row.setAttribute("aria-pressed", String(kept === game));
          show(kept);
        });
        return row;
      };
      model.top.forEach((game, i) => {
        const row = el(`<button type="button">
          <span class="swatch" style="background:${look.games[i]}"></span>
          <span class="who"><b>${esc(game.name)}</b><span class="sub">${C.percent(game)} de ton temps</span></span>
          <span class="h">${hm(game.minutes)}</span></button>`);
        row.querySelector(".swatch").after(coverCanvas(game, rect.h < 700 ? 40 : 56));
        list.append(choice(row, i));
      });
      if (S.v === "f" && model.others) {
        const n = model.others.games.length;
        const more = el(`<button type="button" class="more rise" aria-expanded="false" aria-controls="tail">
          <span class="swatch" style="background:${look.games[3]}"></span>
          <span>Et ${many(n, "autre jeu", "autres jeux")} · ${hm(model.others.minutes)}</span><span class="turn" aria-hidden="true">▾</span></button>`);
        const tail = el('<ul class="tail" id="tail" aria-label="Les autres jeux" hidden></ul>');
        model.others.games.forEach((game) => {
          const item = el("<li></li>");
          item.append(choice(el(`<button type="button"><span>${esc(game.name)}</span><span class="sub">${C.percent(game)}</span><b>${hm(game.minutes)}</b></button>`), game.rank));
          tail.append(item);
        });
        const open = (on) => {
          more.setAttribute("aria-expanded", String(on));
          tail.hidden = !on;
          words.classList.toggle("open", on);
        };
        more.addEventListener("click", () => open(tail.hidden));
        words.addEventListener("keydown", (e) => {
          if (e.key !== "Escape" || tail.hidden) return;
          e.stopPropagation();
          open(false);
          more.focus();
        });
        list.after(more, tail);
        if (query.get("list") === "open") {
          open(true);
          const pick = query.get("pick");
          if (pick !== null) tail.querySelectorAll("button")[+pick]?.click();
        }
      }
      paint(1);
    } else {
      const f = model.fact;
      words.innerHTML = `<p class="kicker rise">Ton anecdote</p>
        <h1 class="said rise">${f.when}, ${f.said}.</h1>
        <p class="line rise">${esc(f.detail)}</p>`;
      focus = { zone: f.zone };
      paint(1);
    }
  }

  /* B: large type, one thing per screen; the drawing waits for the end. */
  function sceneB(stage, look) {
    const page = el('<div class="page"></div>');
    stage.append(page);
    if (S.view === "year") {
      const from = Date.UTC(model.year, 0, 1);
      let strip = "";
      if (S.period === "year") {
        const played = new Set();
        model.fact?.days.forEach((_, d) => played.add(Math.round((Date.parse(d) - from) / 864e5)));
        if (model.fact) strip = `<div class="rise"><div class="days" role="img" aria-label="Un trait par jour de l’année, plein les jours joués">${Array.from({ length: 365 }, (_, i) => `<i class="${played.has(i) ? "on" : ""}"></i>`).join("")}</div><p class="line">Un trait par jour, du 1er janvier au 31 décembre. ${model.since}</p></div>`;
      }
      page.innerHTML = `<h1 class="rise">${TITLES.year()} ${when()}</h1>
        <div class="rise">${bigNumber(model.total, "giant")}</div>
        <div class="pair rise"><div><span class="num">${model.daysPlayed}</span><span class="line">${model.daysPlayed > 1 ? "jours joués" : "jour joué"}</span></div>
        <div><span class="num">${model.games.length}</span><span class="line">${model.games.length > 1 ? "jeux" : "jeu"}</span></div></div>${strip}`;
    } else if (S.view === "podium") {
      page.innerHTML = `<h1 class="rise">${TITLES.podium()}</h1><div></div>`;
      const list = page.lastElementChild;
      model.top.forEach((game, i) => {
        const row = el(`<div class="rank rise" style="animation-delay:${i * 110}ms">
          <div><b>${esc(game.name)}</b><div class="meter"><i class="grow" style="width:${Math.max(game.share, 1)}%;background:${look.games[i]}"></i></div><p class="line">${hm(game.minutes)}</p></div>
          <span class="num pct">${game.share}\u00a0%</span></div>`);
        row.prepend(coverCanvas(game, stage.clientHeight < 700 ? 56 : 80));
        list.append(row);
      });
    } else {
      const f = model.fact;
      const order = [1, 2, 3, 4, 5, 6, 0];
      page.innerHTML = `<p class="kicker rise">Ton anecdote</p>
        <h1 class="said rise">${f.when},<br>tu as joué <em>${hm(f.minutes)}</em>.</h1>
        <p class="line rise">${esc(f.detail)}</p>
        <div class="week rise" aria-hidden="true">${order.map((d) => `<div class="${d === f.date.getUTCDay() ? "on" : ""}">${window.Model.WEEKDAYS[d].slice(0, 3)}.</div>`).join("")}</div>`;
    }
  }

  /* C: the covers carry the story, inside the app. */
  function sceneC(stage, look, rect) {
    const page = el('<div class="page"></div>');
    stage.append(page);
    const small = rect.h < 700;
    const base = Math.min(rect.w * 0.19, rect.h * 0.24);
    const figure = (game, i, width, caption) => {
      const node = el(`<figure class="rise" style="animation-delay:${i * 100}ms"><figcaption>${caption}</figcaption></figure>`);
      node.prepend(coverCanvas(game, width));
      return node;
    };
    if (S.view === "year") {
      page.innerHTML = `<h1 class="rise">${TITLES.year()} ${when()}</h1><div class="rise">${bigNumber(model.total, "big")}</div>
        <p class="line rise">${counts()}${model.since ? ` · ${model.since.toLowerCase()}` : ""}</p><div class="shelf"></div>`;
      model.top.forEach((game, i) => page.lastElementChild.append(figure(game, i, base * 0.72, `<b>${esc(game.name)}</b>`)));
    } else if (S.view === "podium") {
      page.innerHTML = `<h1 class="rise">${TITLES.podium()}</h1><div class="shelf"></div>`;
      const shelf = page.lastElementChild;
      const order = model.top.length === 3 ? [1, 0, 2] : model.top.length === 2 ? [1, 0] : [0];
      const heights = [small ? 72 : 100, small ? 56 : 74, small ? 42 : 50];
      for (const i of order) {
        const game = model.top[i];
        const node = figure(game, i, i === 0 ? base * 0.86 : base * 0.7, `<b>${esc(game.name)}</b><span class="h">${hm(game.minutes)}</span><span>${game.share}\u00a0% du total</span>`);
        node.append(el(`<div class="step" style="height:${heights[i]}px;border-color:${look.games[i]}">${i + 1}</div>`));
        shelf.append(node);
      }
    } else {
      const f = model.fact;
      page.innerHTML = `<h1 class="rise">${f.when}, ${f.said}.</h1><p class="line rise">${esc(f.detail)}</p><div class="calendar rise" role="img" aria-label="Calendrier, le jour en question mis en avant"></div>`;
      const y = f.date.getUTCFullYear();
      const m = f.date.getUTCMonth();
      const cells = ["lun", "mar", "mer", "jeu", "ven", "sam", "dim"].map((d) => `<em>${d}</em>`);
      for (let i = 0; i < (new Date(Date.UTC(y, m, 1)).getUTCDay() + 6) % 7; i++) cells.push("<i></i>");
      for (let d = 1; d <= new Date(Date.UTC(y, m + 1, 0)).getUTCDate(); d++) {
        const key = new Date(Date.UTC(y, m, d)).toISOString().slice(0, 10);
        cells.push(`<span class="${d === f.date.getUTCDate() ? "best" : f.days.has(key) ? "played" : ""}">${d}</span>`);
      }
      page.lastElementChild.innerHTML = cells.join("");
    }
  }

  function rewind(host, rect) {
    const look = C.lookOf(S.v, S.theme);
    const node = el(`<div class="rewind ${S.v === "f" ? "a f" : S.v} ${still() ? "still" : ""}" style="--r-bg:${look.bg};--r-text:${look.text};--r-muted:${look.muted};--r-accent:${look.accent}"><div class="stage"></div></div>`);
    host.append(node);
    const stage = node.firstElementChild;
    const size = { w: Math.min(rect.w, 1720), h: rect.h };

    if (model.empty) {
      stage.append(el(`<div class="blank"><h1>${model.empty === "hidden" ? "Tous les jeux sont masqués" : "Ton Rewind t’attend"}</h1>
        <p>${model.empty === "hidden" ? "Affiche au moins un jeu dans l’écran Partage pour retrouver ton bilan." : "Lance un jeu reconnu par Playprint : dès ta première session, ton bilan et ton empreinte apparaîtront ici."}</p>
        <button type="button" class="solid" data-view="share">${model.empty === "hidden" ? "Ouvrir Partage" : "Fermer"}</button></div>`));
      return;
    }
    if (S.view === "fact" && !model.fact) S.view = "podium";
    stage.append(bar(), foot());

    if (S.view === "print") {
      const final = finalCard();
      stage.append(final);
      if (S.v !== "c" && !still()) {
        // The empreinte draws itself, month by month, inside the card.
        const canvas = final.querySelector("canvas");
        animate(1300, (progress) => C.render(canvas, model, { ...cardOptions(), progress }));
      }
    } else ({ f: sceneA, a: sceneA, b: sceneB, c: sceneC })[S.v](stage, look, size);
  }

  /* ---------- App shell and share screen ---------- */

  function shell(host) {
    const node = el(`<div class="shell"><nav class="sidebar" aria-label="Écrans">
      <div class="brand"><svg width="40" height="40" viewBox="0 0 64 64" aria-hidden="true"><path fill="none" stroke="var(--action)" stroke-width="6" stroke-linecap="round" stroke-linejoin="round" d="M8 53V17C8 8.1 15.3 4.9 23 9L51 24.4C58.1 28.3 58.1 35.8 51 39.7L27 53C21.8 56 18 53.3 18 47.3V22.3C18 18.5 20.7 18 24.1 19.8L42.6 30C44.5 31.1 44.4 33 42.6 34L31.4 40.2C28.7 41.7 27.6 40.3 27.6 37.8V31.5"/></svg>Playprint</div>
      <div class="nav"><span>Aperçu</span><span>Jeux</span><button type="button" data-view="year" aria-current="page">Rewind</button><span>Réglages</span></div>
      <div class="profile"><span class="avatar">${esc((nickname.trim() || "?")[0].toUpperCase())}</span><span><b>${esc(nickname.trim() || "Ton profil")}</b>Profil local</span></div>
    </nav><div class="content"></div></div>`);
    host.append(node);
    return node.lastElementChild;
  }

  function share(host) {
    const content = shell(host);
    const names = window.DATA.games;
    const off = hidden();
    const page = el(`<div class="share">
      <header><h1>Partage</h1><button type="button" class="button" data-view="year">Revoir le Rewind</button></header>
      <div class="layout">
        <div class="side">
          <div class="preview"></div>
          <div class="discord"><p class="muted">Taille dans Discord (400 px)</p></div>
        </div>
        <div class="options">
          <fieldset><legend>Jeux sur la carte</legend>
            <div class="games-list">${model.allGames.map((id) => `<label class="check"><input type="checkbox" data-game="${id}" ${off.includes(id) ? "" : "checked"}>${esc(names[id])}</label>`).join("") || '<p class="muted">Aucun jeu sur cette période.</p>'}</div>
          </fieldset>
          <fieldset><legend>Ce qui apparaît</legend>
            <label class="check"><input type="checkbox" id="covers" ${S.covers === "on" ? "checked" : ""}>Jaquettes</label>
            <label class="check"><input type="checkbox" id="nick" ${S.nick === "on" ? "checked" : ""}>Pseudo</label>
            <input class="field" id="nickname" maxlength="24" aria-label="Pseudo" value="${esc(nickname)}" ${S.nick === "on" ? "" : "disabled"}>
          </fieldset>
          <div class="actions">
            <button type="button" class="button primary" id="copy" ${model.empty ? "disabled" : ""}>Copier l’image</button>
            <button type="button" class="button" id="save" ${model.empty ? "disabled" : ""}>Enregistrer en PNG</button>
            ${model.empty === "hidden" ? '<p class="reason" role="status">Export impossible : tous les jeux sont masqués. Coches-en au moins un.</p>' : model.empty ? '<p class="reason" role="status">Export impossible : aucune session sur cette période.</p>' : '<p class="muted">Playprint n’envoie rien. C’est toi qui colles l’image où tu veux.</p>'}
          </div>
        </div>
      </div>
    </div>`);
    content.append(page);
    const preview = page.querySelector(".preview");
    const draw = () => {
      preview.replaceChildren(cardCanvas());
      const small = C.shrink(preview.firstChild, 400);
      small.setAttribute("aria-hidden", "true");
      const box = page.querySelector(".discord");
      box.querySelector("canvas")?.remove();
      box.append(small);
    };
    draw();

    page.querySelectorAll("[data-game]").forEach((box) =>
      box.addEventListener("change", () => {
        const next = [...page.querySelectorAll("[data-game]")].filter((b) => !b.checked).map((b) => b.dataset.game);
        const top = content.scrollTop;
        const inList = page.querySelector(".games-list").scrollTop;
        set({ hide: next.join(",") });
        root.querySelector(".content").scrollTop = top;
        root.querySelector(".games-list").scrollTop = inList;
      }),
    );
    page.querySelector("#covers").addEventListener("change", (e) => set({ covers: e.target.checked ? "on" : "off" }));
    page.querySelector("#nick").addEventListener("change", (e) => set({ nick: e.target.checked ? "on" : "off" }));
    page.querySelector("#nickname").addEventListener("input", (e) => {
      nickname = e.target.value;
      draw();
    });
    page.querySelector("#copy").addEventListener("click", () => {
      // Simulated on purpose: the mockup never touches the clipboard.
      root.querySelector(".toast")?.remove();
      const note = el('<div class="toast" role="status">Image copiée · Colle-la dans Discord avec Ctrl+V<small>Simulé dans la maquette : ton presse-papiers n’a pas changé.</small></div>');
      content.parentElement.parentElement.append(note);
      clearTimeout(toast);
      toast = setTimeout(() => note.remove(), 4000);
    });
    page.querySelector("#save").addEventListener("click", () =>
      preview.firstChild.toBlob((blob) => {
        const link = document.createElement("a");
        link.href = URL.createObjectURL(blob);
        link.download = `playprint-rewind-${model.year}.png`;
        link.click();
        URL.revokeObjectURL(link.href);
      }),
    );
  }

  /* ---------- Page ---------- */

  function fit(node, w, h) {
    const scale = Math.min(1, innerWidth / w, innerHeight / h);
    node.style.width = `${w}px`;
    node.style.height = `${h}px`;
    node.style.transform = `scale(${scale}) translate(-50%, -50%)`;
  }

  function render() {
    cancelAnimationFrame(frame);
    document.documentElement.dataset.theme = S.theme;
    model = window.Model.build({ data: S.data, period: S.period, year: S.period === "year" ? +S.year : 2026, hidden: hidden() });
    root.replaceChildren();
    document.querySelectorAll("#panel select").forEach((s) => (s.value = S[s.name]));

    if (S.view === "card") {
      const wrap = el('<div class="alone"></div>');
      const full = cardCanvas();
      const asked = +S.size;
      const canvas = asked < 1600 ? C.shrink(full, asked) : full;
      const width = Math.min(asked, innerWidth, (innerHeight * 16) / 9);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${(width * 9) / 16}px`;
      wrap.append(canvas);
      if (width < asked && query.get("panel") !== "off") wrap.append(el(`<p>Affichée à ${Math.round((width / asked) * 100)}\u00a0% de ${asked} px</p>`));
      root.append(wrap);
      return;
    }

    const [w, h] = SIZES[S.win];
    const win = el('<div class="window"></div>');
    root.append(win);
    fit(win, w, h);
    if (S.view === "share") return share(win);
    // C lives inside the app; A and B take the whole window.
    if (S.v === "c") rewind(shell(win), { w: w - 224, h });
    else rewind(win, { w, h });
  }

  function panel() {
    if (query.get("panel") === "off") return;
    const node = el(`<details ${query.get("panel") === "open" ? "open" : ""}><summary>Réglages de la maquette</summary><div class="box">${Object.entries(SETTINGS)
      .map(([k, [name, options]]) => `<label>${name}<select name="${k}">${options.map(([v, t]) => `<option value="${v}">${t}</option>`).join("")}</select></label>`)
      .join("")}<span>Données fictives. ← → : avancer, C : carte, Échap : Partage.</span></div></details>`);
    node.addEventListener("change", (e) => set({ [e.target.name]: e.target.value }));
    document.getElementById("panel").append(node);
  }

  root.addEventListener("click", (e) => {
    const view = e.target.closest("[data-view]");
    if (view) return set({ view: view.dataset.view });
    const step = e.target.closest("[data-go]");
    if (step) return go(+step.dataset.go);
    // A click on the bare rewind moves on.
    if (e.target.closest(".rewind") && !e.target.closest("button, select, .tail, .final, .blank, .bar, .foot")) go(1);
  });

  addEventListener("keydown", (e) => {
    if (e.target.closest?.("#panel, input, select") || e.ctrlKey || e.altKey || e.metaKey) return;
    if (S.view === "share" || model.empty) return;
    if (S.view === "card") {
      if (e.key === "Escape") set({ view: "share" });
      return;
    }
    const onButton = e.target.closest?.("button");
    if (e.key === "ArrowRight" || ((e.key === " " || e.key === "Enter") && !onButton)) {
      e.preventDefault();
      go(1);
    } else if (e.key === "ArrowLeft") go(-1);
    else if (e.key === "Escape") set({ view: "share" });
    else if (e.key.toLowerCase() === "c") set({ view: "print" });
    else if (steps()[+e.key - 1]) set({ view: steps()[+e.key - 1] });
  });

  addEventListener("resize", () => render());

  panel();
  Promise.all(["700 20px Inter", "400 20px Inter", "700 20px 'Space Grotesk'"].map((f) => document.fonts.load(f))).then(() => {
    render();
    document.body.dataset.ready = "1";
  });
})();
