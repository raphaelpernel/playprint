/** The shared card on its own page, before a screen of the app shows it. */
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { Card } from "../share/Card";
import { movingRatio, paintScene } from "../rewind/scene";
import { cardColours, type CardTheme } from "../share/colours";
import { drawEmpreinte } from "../share/empreinte";
import { cardFile, type CardRequest } from "../share/file";
import { chunkNames } from "../share/png";
import { prepare, type Print } from "../share/shape";
import { factText } from "../share/words";
import { CARDS } from "./cards";
import "./card.css";

export function showCard(name: string, width: string, view: string, theme: EventTarget & { matches: boolean }) {
  const found = CARDS[name] ?? CARDS["year"];
  const root = document.getElementById("root");
  if (!found || !root) return;
  const follow = (changed: () => void) => {
    theme.addEventListener("change", changed);
    return () => theme.removeEventListener("change", changed);
  };
  const { figures, nickname, covers } = found;
  function Page() {
    const dark = useSyncExternalStore(follow, () => theme.matches);
    const side: CardTheme = dark ? "dark" : "light";
    const request = useMemo<CardRequest>(
      () => ({ figures, nickname, covers, theme: side }),
      [side],
    );
    const fact = factText(request.figures);
    if (view === "motion") return <Motion request={request} />;
    if (view === "rewind") return <Rewind request={request} />;
    if (view === "file") return <File request={request} />;
    return (
      <main className="preview-cards" data-card={side}>
        {(width === "both" ? [1600, 400] : [Number(width)]).map((one) => (
          <div key={one} style={{ width: one }}>
            <Card request={request} />
          </div>
        ))}
        <p>{fact ? `${fact.said}. ${fact.detail}` : "Pas d’anecdote."}</p>
      </main>
    );
  }
  createRoot(root).render(<Page />);
}

/** One moment of the animation, in seconds: the period drawn zone by zone, then
 *  each game lit in turn. */
function drawMoment(ctx: CanvasRenderingContext2D, request: CardRequest, print: Print, at: number) {
  const colours = cardColours(request.theme);
  const game = Math.floor(at - 2.4);
  const part = (at - 2.4) % 1;
  ctx.fillStyle = colours.back;
  ctx.fillRect(0, 0, 900, 720);
  drawEmpreinte(ctx, print, {
    x: 400,
    y: 360,
    scale: 4,
    colours,
    progress: Math.min(1, at / 2),
    ...(game >= 0 && { focus: { game, strength: Math.min(1, part * 5, (1 - part) * 5) } }),
  });
}

const place = (list: number[], part: number) =>
  ([...list].sort((a, b) => a - b)[Math.floor(list.length * part)] ?? 0).toFixed(1);

/** What a frame costs, all of it, also in a page that nobody looks at, which gets no
 *  animation frame. Reading a pixel waits for the pictures: once after some frames,
 *  on a new canvas each time, since a canvas that is often read leaves the graphics
 *  card. First the zones that come one after the other, then only the light. */
function cost(
  { width, height }: { width: number; height: number },
  draw: (ctx: CanvasRenderingContext2D, at: number) => void,
): string {
  const [ROUNDS, FRAMES] = [15, 8];
  const measure = (name: string, momentOf: (part: number) => number) => {
    const [works, wholes]: [number[], number[]] = [[], []];
    for (let round = -2; round < ROUNDS; round++) {
      // One more column than what is painted: a frame that covers everything would
      // make the browser forget the ones before.
      const canvas = Object.assign(document.createElement("canvas"), { width: width + 1, height });
      const ctx = canvas.getContext("2d");
      if (!ctx) return "";
      draw(ctx, momentOf(0));
      const begun = performance.now();
      for (let frame = 0; frame < FRAMES; frame++) {
        draw(ctx, momentOf((Math.max(0, round) + frame / FRAMES) / ROUNDS));
      }
      const worked = performance.now();
      ctx.getImageData(0, 0, 1, 1);
      // The first ones also prepare the code.
      if (round < 0) continue;
      works.push((worked - begun) / FRAMES);
      wholes.push((performance.now() - begun) / FRAMES);
    }
    return `${name} : ${place(wholes, 0.5)} ms, au mieux ${place(wholes, 0)} ms, au pire ${place(wholes, 0.99)} ms (dont calcul ${place(works, 0.5)} ms).`;
  };
  return `${measure("Tracé", (part) => 0.02 + part * 1.96)} ${measure("Lumière", (part) => 2.42 + part * 3)}`;
}

/** The empreinte in motion, over and over, with its cost and its real pace. */
function Motion({ request }: { request: CardRequest }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const print = useMemo(() => prepare(request.figures), [request]);
  const [paid] = useState(() =>
    cost({ width: 900, height: 720 }, (ctx, at) => drawMoment(ctx, request, print, at)),
  );
  const [pace, setPace] = useState("Rythme : en attente d’un écran.");
  useEffect(() => {
    const ctx = canvas.current?.getContext("2d");
    if (!ctx) return;
    const games = Math.min(request.figures.games.length, 6);
    const start = performance.now();
    const frames: number[] = [];
    let before = start;
    let next = 0;
    const draw = (now: number) => {
      drawMoment(ctx, request, print, (Math.max(0, now - start) / 1000) % (2.4 + games));
      frames.push(now - before);
      before = now;
      if (frames.length === 120) {
        const late = frames.filter((frame) => frame > 17.5).length;
        setPace(`Rythme : une image toutes les ${place(frames, 0.5)} ms, ${late} en retard sur 120.`);
        frames.length = 0;
      }
      next = requestAnimationFrame(draw);
    };
    next = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(next);
  }, [request, print]);
  return (
    <main className="preview-cards" data-card={request.theme}>
      <canvas ref={canvas} width={900} height={720} />
      <p id="measure">
        {paid} {pace}
      </p>
    </main>
  );
}

/** The place of the drawing of the Rewind in windows of 1024 x 680, 1280 x 800 and
 *  2560 x 1080, then the second one on a screen at 200 %. */
const PLACES = [
  { width: 566, height: 528, ratio: 1 },
  { width: 717, height: 648, ratio: 1 },
  { width: 977, height: 928, ratio: 1 },
  { width: 717, height: 648, ratio: 2 },
];

/** What a frame of the Rewind costs, with the names of its months. */
function Rewind({ request }: { request: CardRequest }) {
  const [paid] = useState(() => {
    const print = prepare(request.figures);
    const colours = cardColours(request.theme);
    return PLACES.map((size) => {
      const { width, height } = size;
      const ratio = movingRatio(width, height, size.ratio);
      const canvas = { width: Math.round(width * ratio), height: Math.round(height * ratio) };
      const said = cost(canvas, (ctx, at) => {
        const game = Math.floor(at - 2.4);
        const part = (at - 2.4) % 1;
        paintScene(ctx, {
          year: request.figures,
          print,
          colours,
          width,
          height,
          ratio,
          progress: Math.min(1, at / 2),
          // Two games, then the month of an anecdote.
          focus:
            game >= 0
              ? { ...(game < 2 ? { game } : { zone: 8 }), strength: Math.min(1, part * 5, (1 - part) * 5) }
              : undefined,
        });
      });
      return `${width} × ${height} à ${size.ratio * 100} %. ${said}`;
    });
  });
  return (
    <main className="preview-cards" data-card={request.theme}>
      <div id="measure">
        {paid.map((line) => (
          <p key={line}>{line}</p>
        ))}
      </div>
    </main>
  );
}

/** The real PNG, and what it is made of. */
function File({ request }: { request: CardRequest }) {
  const [file, setFile] = useState<{ address?: string; said: string }>({ said: "Création…" });
  useEffect(() => {
    let address = "";
    let wanted = true;
    cardFile(request).then(
      async (blob) => {
        const names = chunkNames(new Uint8Array(await blob.arrayBuffer()));
        const { width, height } = await createImageBitmap(blob);
        if (!wanted) return;
        address = URL.createObjectURL(blob);
        const kinds = [...new Set(names)].map(
          (name) => `${name} × ${names.filter((one) => one === name).length}`,
        );
        setFile({
          address,
          said: `${width} × ${height}, ${Math.round(blob.size / 1024)} Ko. ${kinds.join(", ")}.`,
        });
      },
      (error: unknown) => wanted && setFile({ said: String(error) }),
    );
    return () => {
      wanted = false;
      URL.revokeObjectURL(address);
    };
  }, [request]);
  return (
    <main className="preview-cards" data-card={request.theme}>
      {file.address && <img src={file.address} width={1600} alt="" />}
      <p id="file">{file.said}</p>
    </main>
  );
}
