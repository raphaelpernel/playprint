import type { Art, Game } from "../api";
import { COVER, picture, SHORT_COVER, WIDE, type Scene } from "./pictures";

/** What stands for the covers of one game. */
export interface Drawn {
  scene: Scene;
  /** Where the title is printed on the cover, if it is. */
  title?: "top" | "foot";
  ink?: string;
  cover?: boolean;
  wide?: boolean;
  /** 3:4 instead of 2:3. */
  short?: boolean;
  /** The file is damaged: the page has to fall back to the initials. */
  broken?: boolean;
}

const BROKEN = "data:image/png;base64,AAAA";
const OWN: Drawn = { scene: "tide", cover: true };
const VERSION = 1;
const OWN_VERSION = 2;

/** `first` has the games as the state gives them: a new name keeps its picture. */
export function artOf(
  games: Game[],
  first: Game[],
  drawn: Record<string, Drawn>,
  own: Set<number>,
): Art[] {
  return games.flatMap((game) => {
    const one = drawn[first.find(({ id }) => id === game.id)?.name ?? ""];
    const chosen = own.has(game.id);
    if (!one && !chosen) return [];
    const { cover = true, wide = false, short = false } = one ?? { cover: false };
    const size = short ? SHORT_COVER : COVER;
    return [
      {
        gameId: game.id,
        cover: chosen
          ? { ...COVER, version: OWN_VERSION }
          : cover
            ? { ...size, version: VERSION }
            : null,
        wide: wide ? { ...WIDE, version: VERSION } : null,
        chosen,
        damaged: one?.broken === true,
      },
    ];
  });
}

const made = new Map<string, string>();

/** The address of a picture, from what the page asks: `<game>-<kind>-<version>`. */
export function drawnAddress(asked: string, games: Game[], drawn: Record<string, Drawn>) {
  const known = made.get(asked);
  if (known) return known;
  const [id, kind, version] = asked.split("-");
  const name = games.find((game) => game.id === Number(id))?.name ?? "";
  const one = version === String(OWN_VERSION) && kind === "cover" ? OWN : drawn[name];
  const address =
    !one || one.broken
      ? BROKEN
      : picture(
          one.scene,
          kind === "wide" ? WIDE : one.short ? SHORT_COVER : COVER,
          kind === "cover" && one.title
            ? { text: name, place: one.title, ink: one.ink ?? "#ffffff" }
            : undefined,
        );
  made.set(asked, address);
  return address;
}
