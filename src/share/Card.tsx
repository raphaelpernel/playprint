import { useEffect, useRef } from "react";
import { shortDuration } from "../format";
import { HEIGHT, WIDTH, type CoverPicture } from "./drawCard";
import { TOP } from "./figures";
import { paint, type CardRequest } from "./file";
import { fontsLoaded, loadCover } from "./pictures";
import { emptyText, periodName } from "./words";
import "./card.css";

/** How long the card stays empty for its fonts, in milliseconds. */
const SOON = 1000;

/** The card as it will be shared, at any width, or why there is none. Keep
 *  `request` the same object as long as nothing changes. */
export function Card({ request }: { request: CardRequest }) {
  const { figures, theme } = request;
  const canvas = useRef<HTMLCanvasElement>(null);
  const empty = emptyText(figures);

  useEffect(() => {
    let wanted = true;
    const pictures = new Map<number, CoverPicture | null>();
    let ready = false;
    const draw = () => {
      if (wanted && ready && canvas.current) paint(canvas.current, request, pictures);
    };
    // Late fonts only change the letters: the card is shown with others, then drawn
    // again when they come. The file waits for them, or is not made.
    const show = () => {
      ready = true;
      draw();
    };
    const late = setTimeout(show, SOON);
    void fontsLoaded().then(() => {
      clearTimeout(late);
      show();
    });
    for (const { id } of request.figures.games.slice(0, TOP)) {
      void loadCover(request.covers(id)).then((picture) => {
        pictures.set(id, picture);
        draw();
      });
    }
    return () => {
      wanted = false;
      clearTimeout(late);
    };
  }, [request]);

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
      aria-label={`${periodName(figures)} : ${shortDuration(figures.totalMs)}. ${top.join(", ")}.`}
    />
  );
}
