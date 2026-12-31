import { TOP } from "./figures";

/** What one line shows in one zone: a colour, and the games it stands for. */
export interface Line {
  /** 0 to 2 for the first three games, 3 for all the others. */
  colour: number;
  /** Places in the ranking. */
  games: number[];
}

/** Shares `lines` between parts, in whole lines. Each part above zero has one.
 *  Every other line goes to the part that lacks the most compared with its exact
 *  share, the first one on a tie. Needs as many lines as there are such parts. */
export function allot(parts: number[], lines: number): number[] {
  const total = parts.reduce((sum, part) => sum + part, 0);
  const given: number[] = parts.map((part) => (part > 0 ? 1 : 0));
  if (total <= 0) return given;
  for (let left = lines - given.reduce((sum, one) => sum + one, 0); left > 0; left--) {
    let neediest = 0;
    let most = -Infinity;
    parts.forEach((part, index) => {
      const lack = part > 0 ? (part / total) * lines - (given[index] ?? 0) : -Infinity;
      // Rounding errors must not decide between equals.
      if (lack > most + 1e-9) [neediest, most] = [index, lack];
    });
    given[neediest] = (given[neediest] ?? 0) + 1;
  }
  return given;
}

/** The lines of one zone, from the inside, in the order of the ranking of the
 *  whole period: a colour stays at its place from a zone to the next.
 *
 *  Four colours share the lines: the first three games, and all the others. A
 *  colour with hours keeps a line, a game does not: proportion comes first. The
 *  others each have a line when their colour has enough of them; when it has not,
 *  neighbours in the ranking share one, and choosing one lights the shared line. */
export function linesOf(games: number[], lines: number): Line[] {
  const own = games.slice(0, TOP);
  const others = games.slice(TOP);
  const rest = others.reduce((sum, ms) => sum + ms, 0);
  const given = allot([...own, rest], lines);
  const drawn: Line[] = own.flatMap((_, rank) =>
    Array.from({ length: given[rank] ?? 0 }, () => ({ colour: rank, games: [rank] })),
  );
  const room = given[own.length] ?? 0;
  const present = others.flatMap((ms, index) => (ms > 0 ? [index] : []));
  if (room === 0) return drawn;
  if (present.length <= room) {
    const each = allot(present.map((index) => others[index] ?? 0), room);
    present.forEach((index, at) => {
      for (let line = 0; line < (each[at] ?? 0); line++) {
        drawn.push({ colour: TOP, games: [index + TOP] });
      }
    });
    return drawn;
  }
  const shared: Line[] = Array.from({ length: room }, () => ({ colour: TOP, games: [] }));
  present.forEach((index, at) => {
    shared[Math.floor((at * room) / present.length)]?.games.push(index + TOP);
  });
  return [...drawn, ...shared];
}
