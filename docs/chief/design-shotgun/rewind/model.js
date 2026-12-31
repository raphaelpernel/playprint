/* eslint-disable -- throwaway mockup, not part of the app */
// Everything a screen says comes from here: the data state, the period and the
// hidden games go in, totals and empreinte zones come out. No randomness.
(() => {
  const MONTHS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
  const WEEKDAYS = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
  const NB = "\u00a0";
  const two = (n) => String(n).padStart(2, "0");
  const date = (year, md) => new Date(`${year}-${md}T00:00:00Z`);
  const iso = (d) => d.toISOString().slice(0, 10);
  const dayOfYear = (d) => Math.round((d - Date.UTC(d.getUTCFullYear(), 0, 1)) / 864e5);
  const dayName = (d) => (d.getUTCDate() === 1 ? "1er" : String(d.getUTCDate()));

  const hm = (minutes) => {
    const m = Math.round(minutes);
    const h = Math.floor(m / 60);
    if (!h) return `${m}${NB}min`;
    return m % 60 ? `${h}${NB}h${NB}${two(m % 60)}` : `${h}${NB}h`;
  };

  /** The three-game year, some of its sessions handed to other games. The hours
   *  of the year never change. */
  function spread(base, kind) {
    let n = 0;
    if (kind === "12") {
      // Nine smaller games, the first ones played more than the last.
      const turns = [9, 8, 7, 6, 5, 4, 3, 2, 1].flatMap((weight, i) => Array(weight).fill(i));
      return base.map((x, i) => ((i * 61) % 100 < 14 ? { ...x, game: 3 + (n < 9 ? n++ : turns[(n++ * 7) % turns.length]) } : x));
    }
    if (kind === "40") {
      // Every one of the 37 others at least once.
      return base.map((x, i) => ((i * 61) % 100 < 30 ? { ...x, game: n < 37 ? 3 + n++ : 3 + ((n++ * 7) % 12) } : x));
    }
    // One game at about 90 %, five small ones.
    return base.map((x, i) => ({ ...x, game: i % 10 === 5 ? 3 + (n++ % 5) : 0 }));
  }

  /** The sessions of one data state, as { day, game, minutes }, both years. */
  function sessionsOf(state) {
    const three = window.DATA.sessions.map(([md, game, minutes]) => ({ day: `2026-${md}`, game, minutes }));
    const all = ["12", "40", "90"].includes(state) ? spread(three, state) : three;
    // 2025 only has its last three months: tracking started in early October.
    const before = all
      .filter((s) => s.day >= "2026-10-04")
      .map((s) => ({ day: `2025-${s.day.slice(5)}`, game: s.game < 3 ? (s.game + 1) % 3 : s.game, minutes: s.minutes }));
    const full = before.concat(all);
    const s = (day, game, minutes) => ({ day, game, minutes });
    switch (state) {
      case "two":
        return [s("2026-12-30", 0, 134), s("2026-12-30", 1, 52), s("2026-12-31", 0, 96), s("2026-12-31", 0, 71)];
      case "one":
        return full.map((x) => ({ ...x, game: 0 }));
      case "crush":
        return full.map((x, i) => ({ ...x, game: i % 11 === 0 ? 1 : i % 23 === 5 ? 2 : 0 }));
      case "even":
        return full.map((x, i) => ({ ...x, game: i % 3, minutes: 110 + ((i % 3) * 37 + Math.floor(i / 3) * 53) % 90 }));
      case "none":
        return [];
      default:
        return full;
    }
  }

  function range(period, year, sessions) {
    // "Today" is the last day of the chosen year: the data is fictional.
    const last = sessions.filter((s) => s.day.startsWith(String(year))).map((s) => s.day).sort().pop();
    const end = date(year, "12-31");
    if (period === "year") return { from: date(year, "01-01"), to: end };
    if (period === "month") return { from: date(year, "12-01"), to: end };
    const to = last && last >= `${year}-12-25` ? end : last ? new Date(last + "T00:00:00Z") : end;
    return { from: new Date(+to - 6 * 864e5), to };
  }

  function periodText(period, year, { from, to }) {
    if (period === "year") return `Rewind ${year}`;
    if (period === "month") return `Décembre ${year}`;
    const start = from.getUTCMonth() === to.getUTCMonth() ? dayName(from) : `${dayName(from)} ${MONTHS[from.getUTCMonth()]}`;
    return `${start} – ${dayName(to)} ${MONTHS[to.getUTCMonth()]} ${year}`;
  }

  function build({ data, period, year, hidden }) {
    const raw = sessionsOf(data);
    const window_ = range(period, year, raw);
    const inPeriod = raw.filter((s) => s.day >= iso(window_.from) && s.day <= iso(window_.to));
    // Hidden games leave before anything is added up.
    const sessions = inPeriod.filter((s) => !hidden.includes(s.game));

    const totals = new Map();
    for (const s of sessions) totals.set(s.game, (totals.get(s.game) || 0) + s.minutes);
    const games = [...totals].sort((a, b) => b[1] - a[1] || a[0] - b[0]).map(([id, minutes], rank) => ({ id, rank, minutes, name: window.DATA.games[id] }));
    const total = games.reduce((n, g) => n + g.minutes, 0);
    let left = 100;
    games.forEach((g, i) => {
      // Always a share of the whole total; three games are made to add up.
      g.share = i === games.length - 1 && games.length <= 3 ? left : Math.round((g.minutes / total) * 100);
      left -= g.share;
    });
    const rankOf = new Map(games.map((g) => [g.id, g.rank]));

    const count = period === "year" ? 12 : Math.round((window_.to - window_.from) / 864e5) + 1;
    const zones = Array.from({ length: count }, (_, i) => {
      const day = new Date(+window_.from + i * 864e5);
      return {
        minutes: 0,
        by: games.map(() => 0),
        label: period === "year" ? MONTHS[i] : `${dayName(day)} ${MONTHS[day.getUTCMonth()]}`,
        short: period === "year" ? ["Jan", "Fév", "Mar", "Avr", "Mai", "Juin", "Juil", "Août", "Sep", "Oct", "Nov", "Déc"][i] : period === "week" ? WEEKDAYS[day.getUTCDay()].slice(0, 3) : String(day.getUTCDate()),
      };
    });
    const weeks = new Array(53).fill(0);
    const days = new Map();
    for (const s of sessions) {
      const d = new Date(s.day + "T00:00:00Z");
      const zone = zones[period === "year" ? d.getUTCMonth() : Math.round((d - window_.from) / 864e5)];
      zone.minutes += s.minutes;
      zone.by[rankOf.get(s.game)] += s.minutes;
      weeks[Math.min(51, Math.floor(dayOfYear(d) / 7))] += s.minutes;
      days.set(s.day, (days.get(s.day) || 0) + s.minutes);
    }
    for (const z of zones) {
      z.top = z.minutes ? z.by.indexOf(Math.max(...z.by)) : -1;
      // The first three games, then all the others together.
      z.groups = [z.by[0] || 0, z.by[1] || 0, z.by[2] || 0, z.by.slice(3).reduce((a, b) => a + b, 0)];
    }

    // One checkable fact: the best day. Nothing below three days played.
    let fact = null;
    if (days.size >= 3) {
      const [day, minutes] = [...days].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0];
      const d = new Date(day + "T00:00:00Z");
      const ofDay = sessions.filter((s) => s.day === day);
      const by = new Map();
      for (const s of ofDay) by.set(s.game, (by.get(s.game) || 0) + s.minutes);
      const main = [...by].sort((a, b) => b[1] - a[1])[0][0];
      const weekday = WEEKDAYS[d.getUTCDay()];
      fact = {
        date: d,
        minutes,
        weekday,
        when: period === "week" ? `Le ${weekday}` : `Le ${weekday} ${dayName(d)} ${MONTHS[d.getUTCMonth()]}`,
        said: `tu as joué ${hm(minutes)}`,
        detail: `C’est ta plus grosse journée ${period === "year" ? "de l’année" : period === "month" ? "du mois" : "des 7 jours"}, surtout sur ${window.DATA.games[main]}.`,
        zone: period === "year" ? d.getUTCMonth() : Math.round((d - window_.from) / 864e5),
        days,
      };
    }

    const first = raw.filter((s) => s.day.startsWith(String(year))).map((s) => s.day).sort()[0];
    const since = period === "year" && first && first > `${year}-01-15` ? `Suivi depuis le ${dayName(new Date(first + "T00:00:00Z"))} ${MONTHS[+first.slice(5, 7) - 1]}` : "";

    return {
      period,
      year,
      zones,
      weeks: period === "year" ? weeks.slice(0, 52) : null,
      // The smallest "full" zone: a few hours never look like a full month.
      full: Math.max(period === "year" ? 12 * 60 : 4 * 60, ...zones.map((z) => z.minutes)),
      games,
      top: games.slice(0, 3),
      others: games.length > 3 ? { games: games.slice(3), minutes: games.slice(3).reduce((n, g) => n + g.minutes, 0) } : null,
      // A year with a single month played: the drawing says what is left to fill.
      seed: period === "year" && zones.filter((z) => z.minutes).length === 1,
      total,
      daysPlayed: days.size,
      fact,
      since,
      label: periodText(period, year, window_),
      hiddenNames: hidden.map((id) => window.DATA.games[id]),
      // What the empty card says: nothing played, or everything hidden.
      empty: total ? "" : inPeriod.length ? "hidden" : "none",
      allGames: [...inPeriod.reduce((m, s) => m.set(s.game, (m.get(s.game) || 0) + s.minutes), new Map())].sort((a, b) => b[1] - a[1]).map(([id]) => id),
    };
  }

  window.Model = { build, hm, MONTHS, WEEKDAYS };
})();
