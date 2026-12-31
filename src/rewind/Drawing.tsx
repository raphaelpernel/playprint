import { useEffect, useImperativeHandle, useLayoutEffect, useRef, useState, type Ref } from "react";
import { cardColours } from "../share/colours";
import type { Focus } from "../share/empreinte";
import { fontsLoaded } from "../share/pictures";
import type { Hours } from "../share/shape";
import { useShownTheme } from "../theme";
import { Scene } from "./scene";

/** A drawing that can be finished before its time. */
export interface Growing {
  /** False when there was nothing left to finish. */
  finish: () => boolean;
}

/** Enough for a sharp line; more only costs time. */
const SHARP = 2;

/** The empreinte of a year with the names of its months, as large as its place. What
 *  it says is also said in words: see `spoken` and `choiceText`. */
export function Drawing({
  year,
  focus,
  still,
  grows = false,
  away = false,
  ref,
}: {
  year: Hours;
  /** What stands out: keep the same object as long as it is the same. */
  focus?: Focus | undefined;
  still: boolean;
  /** Draws itself month by month when it appears, and for each other year. */
  grows?: boolean;
  /** Out of sight: nothing is computed nor painted until it is back. */
  away?: boolean;
  ref?: Ref<Growing>;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [scene] = useState(() => new Scene());
  const theme = useShownTheme();
  /** The last year that drew itself. */
  const grown = useRef<Hours>(undefined);
  useImperativeHandle(ref, () => ({ finish: scene.finish }), [scene]);

  useLayoutEffect(() => {
    const element = canvas.current;
    const place = element?.parentElement;
    if (!element || !place) return;
    scene.attach(element);
    const fit = () =>
      scene.resize(place.clientWidth, place.clientHeight, Math.min(SHARP, devicePixelRatio));
    fit();
    const watch = new ResizeObserver(fit);
    watch.observe(place);
    // The names of the months wait for nothing, and take their letters later.
    void fontsLoaded().then(() => scene.paint());
    return () => {
      watch.disconnect();
      scene.attach(null);
      grown.current = undefined;
    };
  }, [scene]);

  useLayoutEffect(() => {
    if (away) scene.leave();
    else scene.show(year, cardColours(theme));
  }, [scene, year, theme, away]);
  useLayoutEffect(() => {
    if (away || !grows || grown.current === year) return;
    grown.current = year;
    scene.grow(still);
  }, [scene, year, grows, still, away]);
  useEffect(() => {
    if (still) scene.finish();
  }, [scene, still]);
  useLayoutEffect(() => {
    if (!away) scene.light(focus, still);
  }, [scene, year, focus, still, away]);

  return (
    <div className="rewind-drawing" aria-hidden="true">
      <canvas ref={canvas} />
    </div>
  );
}
