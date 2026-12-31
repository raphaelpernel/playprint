import { useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type Ref } from "react";
import type { CardChoice } from "../api";
import { useAllArt } from "../covers";
import { Card } from "../share/Card";
import { cardColours } from "../share/colours";
import { EMPREINTE, HEIGHT, WIDTH } from "../share/drawCard";
import { drawEmpreinte } from "../share/empreinte";
import type { ShareFigures } from "../share/figures";
import type { CardRequest } from "../share/file";
import { coverAddresses } from "../share/pictures";
import { eased, prepare } from "../share/shape";
import { useShownTheme } from "../theme";
import type { Growing } from "./Drawing";
import { Run } from "./run";

export const CARD_MS = 1300;
/** The part of the card that only holds the empreinte. */
export const PART = { x: 880, y: 0, width: WIDTH - 880, height: 612 };

/** The card of the year with every game. Its empreinte draws itself once, over the
 *  finished card, which then shows: the card is the one of the share screen. */
export function LastCard({
  figures,
  choice,
  nickname: ofSettings,
  still,
  ref,
}: {
  figures: ShareFigures;
  choice: CardChoice;
  /** Of Réglages. */
  nickname: string | null;
  still: boolean;
  ref?: Ref<Growing>;
}) {
  const theme = useShownTheme();
  const art = useAllArt();
  const nickname = (choice.withNickname && (choice.nickname ?? ofSettings)) || null;
  const request = useMemo<CardRequest>(
    () => ({
      figures,
      theme,
      nickname,
      covers: (game) => (choice.covers ? coverAddresses(art.get(game)) : []),
    }),
    [figures, theme, nickname, choice.covers, art],
  );

  const canvas = useRef<HTMLCanvasElement>(null);
  const [run] = useState(() => new Run());
  useImperativeHandle(ref, () => ({ finish: () => run.finish() }), [run]);
  useLayoutEffect(() => {
    const element = canvas.current;
    const ctx = element?.getContext("2d");
    if (!element) return;
    const print = prepare(figures);
    const colours = cardColours(theme);
    element.hidden = false;
    run.start(still ? 0 : CARD_MS, (part) => {
      element.hidden = part === 1;
      if (!ctx || part === 1) return;
      ctx.fillStyle = colours.back;
      ctx.fillRect(0, 0, PART.width, PART.height);
      drawEmpreinte(ctx, print, {
        x: EMPREINTE.x - PART.x,
        y: EMPREINTE.y - PART.y,
        scale: EMPREINTE.scale,
        colours,
        progress: eased(part),
      });
    });
    return () => run.stop();
  }, [run, figures, theme, still]);

  return (
    <div className="rewind-card">
      <Card request={request} />
      <canvas
        ref={canvas}
        width={PART.width}
        height={PART.height}
        aria-hidden="true"
        style={{
          left: `${(PART.x / WIDTH) * 100}%`,
          width: `${(PART.width / WIDTH) * 100}%`,
          height: `${(PART.height / HEIGHT) * 100}%`,
        }}
      />
    </div>
  );
}
