import { useEffect, useLayoutEffect, useRef } from "react";
import { shortDuration } from "../format";
import { HEIGHT, WIDTH, type CoverPicture } from "./drawCard";
import { TOP } from "./figures";
import { paint, type CardRequest } from "./file";
import { fontsLoaded, loadCover } from "./pictures";
import { emptyText, periodName } from "./words";
import "./card.css";

/** In place of the words of the card, until its figures are there. */
export const COMING = "Ta carte se met à jour";

/** How long the card stays empty for its fonts, in milliseconds. */
const SOON = 1000;

/** The card as it will be shared, at any width, or why there is none. Keep
 *  `request` the same object as long as nothing changes. `stale` when it still has a
 *  game that was just hidden: no word of it is said any more. */
export function Card({ request, stale = false }: { request: CardRequest; stale?: boolean }) {
  const { figures, theme } = request;
  const canvas = useRef<HTMLCanvasElement>(null);
  const empty = emptyText(figures);

  /** What stays from a request to the next: whether letters may be drawn, the covers
   *  by their addresses, and how to draw the last request. */
  const kept = useRef({
    ready: false,
    covers: new Map<string, CoverPicture | null>(),
    draw: () => {},
  });

  // Before the next paint: a game that was just hidden must not stay on the screen,
  // whatever the fonts and the covers do.
  useLayoutEffect(() => {
    let wanted = true;
    const all = kept.current;
    const top = request.figures.games.slice(0, TOP).map(({ id }) => {
      const addresses = request.covers(id);
      return { id, addresses, key: addresses.join("\n") };
    });
    all.draw = () => {
      if (!wanted || !all.ready || !canvas.current) return;
      const pictures = new Map<number, CoverPicture | null>();
      for (const { id, key } of top) {
        const picture = all.covers.get(key);
        if (picture !== undefined) pictures.set(id, picture);
      }
      paint(canvas.current, request, pictures);
    };
    all.draw();
    for (const { addresses, key } of top) {
      if (all.covers.get(key)) continue;
      void (request.load ?? loadCover)(addresses).then((picture) => {
        all.covers.set(key, picture);
        if (wanted) all.draw();
      });
    }
    return () => {
      wanted = false;
    };
  }, [request]);

  // Late fonts only change the letters: the card is shown with others, then drawn
  // again when they come. The file waits for them, or is not made.
  useEffect(() => {
    const all = kept.current;
    const show = () => {
      all.ready = true;
      all.draw();
    };
    const late = setTimeout(show, SOON);
    void fontsLoaded().then(() => {
      clearTimeout(late);
      show();
    });
    return () => clearTimeout(late);
  }, []);

  if (empty) {
    return (
      <div className="share-card share-card-empty" data-card={theme}>
        <p>{empty.title}</p>
        <p>{empty.detail}</p>
      </div>
    );
  }
  const top = figures.games
    .slice(0, TOP)
    .map(({ name, durationMs }) => `${name} ${shortDuration(durationMs)}`);
  return (
    <canvas
      ref={canvas}
      className="share-card"
      data-card={theme}
      width={WIDTH}
      height={HEIGHT}
      role="img"
      aria-label={
        stale
          ? COMING
          : `${periodName(figures)} : ${shortDuration(figures.totalMs)}. ${top.join(", ")}.`
      }
    />
  );
}
