import { headlineParts, initials, percentText, shortDuration } from "../format";
import { SYMBOL } from "../shell/symbol";
import type { CardColours } from "./colours";
import { drawEmpreinte } from "./empreinte";
import { TOP, type RankedGame, type ShareFigures } from "./figures";
import { prepare } from "./shape";
import { cut, fit, wrap } from "./text";
import { othersText, periodName, sinceText } from "./words";

/** The shared image. The size `copy_png` expects. */
export const WIDTH = 1600;
export const HEIGHT = 900;

/** A picture, null for the initials, undefined while it loads. */
export type Pictures = ReadonlyMap<number, CoverPicture | null>;
export type CoverPicture = CanvasImageSource & { naturalWidth: number; naturalHeight: number };

export interface CardContent {
  figures: ShareFigures;
  nickname: string | null;
  colours: CardColours;
  pictures: Pictures;
}

const LEFT = 80;
const RIGHT = WIDTH - LEFT;
/** What is written beside the empreinte stops here. */
const WORDS = 880;

const RULE = 616;
const COVERS = { top: 640, width: 136, height: 204 };
const BESIDE = 20;
const OTHERS = 200;
const APART = 24;
const TITLE = { size: 36, line: 42 };

export const EMPREINTE = { x: 1204, y: 318, scale: 3.3 };

const HEADLINE = '"Space Grotesk", "Segoe UI", sans-serif';
const UI = 'Inter, "Segoe UI", system-ui, sans-serif';
export const FONTS = [`700 40px ${HEADLINE}`, `700 40px ${UI}`, `400 40px ${UI}`];

interface Style {
  size: number;
  colour: string;
  headline?: boolean;
  light?: boolean;
  /** Of the size. */
  spacing?: number;
}

function dress(ctx: CanvasRenderingContext2D, { size, colour, headline, light, spacing = 0 }: Style) {
  ctx.font = `${light ? 400 : 700} ${size}px ${headline ? HEADLINE : UI}`;
  ctx.letterSpacing = `${(spacing * size).toFixed(2)}px`;
  ctx.fillStyle = colour;
}

/** On one line from its first ink, smaller if needed, then cut. */
function write(
  ctx: CanvasRenderingContext2D,
  text: string,
  x: number,
  y: number,
  width: number,
  style: Style,
  smallest = style.size,
) {
  const measureAt = (size: number) => {
    dress(ctx, { ...style, size });
    return ctx.measureText(text).width;
  };
  const size = fit(style.size, smallest, width, measureAt);
  dress(ctx, { ...style, size });
  const shown = cut(text, width, (part) => ctx.measureText(part).width);
  // Large letters do not start right at their place: this puts their ink there.
  ctx.fillText(shown, x + ctx.measureText(shown).actualBoundingBoxLeft, y);
}

/** Draws the whole card. Only for figures that have something to show. */
export function drawCard(ctx: CanvasRenderingContext2D, card: CardContent) {
  const { figures, colours, nickname } = card;
  ctx.save();
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.fillStyle = colours.back;
  ctx.fillRect(0, 0, WIDTH, HEIGHT);

  drawEmpreinte(ctx, prepare(figures), { ...EMPREINTE, colours });
  drawLogo(ctx, colours);
  const name = nickname?.trim();
  write(ctx, periodName(figures), LEFT, name ? 210 : 226, WORDS - LEFT, {
    size: 88,
    colour: colours.text,
    headline: true,
    spacing: -0.03,
  }, 44);
  if (name) {
    write(ctx, name, LEFT, 278, WORDS - LEFT, { size: 48, colour: colours.muted }, 40);
  }
  const since = sinceText(figures);
  drawTotal(ctx, figures.totalMs, since ? 512 : 530, colours);
  if (since) {
    write(ctx, since, LEFT, 576, WORDS - LEFT, { size: 36, colour: colours.muted, light: true });
  }

  ctx.fillStyle = colours.text;
  ctx.fillRect(LEFT, RULE, RIGHT - LEFT, 3);
  drawGames(ctx, card);
  ctx.restore();
}

function drawLogo(ctx: CanvasRenderingContext2D, colours: CardColours) {
  ctx.save();
  // The line of the symbol goes from 4.8 to 59.4 and from 4.3 to 57.4 of its box.
  ctx.translate(LEFT - 4.8 * 1.16, 50);
  ctx.scale(1.16, 1.16);
  ctx.lineWidth = 6.4;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.strokeStyle = colours.text;
  ctx.stroke(new Path2D(SYMBOL));
  ctx.restore();
  write(ctx, "Playprint", 156, 104, 400, { size: 52, colour: colours.text, spacing: -0.05 });
}

/** "486 h", or "12 h 34": the units smaller. */
function drawTotal(
  ctx: CanvasRenderingContext2D,
  ms: number,
  y: number,
  colours: CardColours,
) {
  const parts = headlineParts(ms).map((text, index) => ({ text, unit: index % 2 === 1 }));
  const styleOf = (unit: boolean, size: number): Style => ({
    size: unit ? size * 0.46 : size,
    colour: unit ? colours.unit : colours.text,
    headline: true,
    spacing: -0.04,
  });
  const space = 0.06;
  const widthAt = (size: number) =>
    parts.reduce((sum, { text, unit }) => {
      dress(ctx, styleOf(unit, size));
      return sum + ctx.measureText(text).width + size * space;
    }, 0);
  const size = fit(270, 80, WORDS - LEFT, widthAt);
  let x = LEFT;
  for (const [index, { text, unit }] of parts.entries()) {
    dress(ctx, styleOf(unit, size));
    const { width, actualBoundingBoxLeft } = ctx.measureText(text);
    if (index === 0) x += actualBoundingBoxLeft;
    ctx.fillText(text, x, y);
    x += width + size * space;
  }
}

function drawGames(ctx: CanvasRenderingContext2D, { figures, colours, pictures }: CardContent) {
  const top = figures.games.slice(0, TOP);
  const { others } = figures;
  const room = RIGHT - LEFT - (others ? OTHERS + APART : 0);
  const pitch = (room + APART) / top.length;
  const width = pitch - APART - COVERS.width - BESIDE;
  const title: Style = { size: TITLE.size, colour: colours.text };
  dress(ctx, title);
  const measure = (text: string) => ctx.measureText(text).width;
  const titles = top.map(({ name }) => wrap(name, width, 2, measure));
  const last = others ? othersText(others.games).split(" ") : [];
  // As many lines everywhere: the hours stay on one row.
  const lines = Math.max(...titles.map((title) => title.length), last.length);
  const hours = COVERS.top + 48 + lines * TITLE.line + 14;

  const column = (x: number, wide: number, texts: string[], ms: number, colour: string, style: Style) => {
    ctx.fillStyle = colour;
    ctx.fillRect(x, COVERS.top, 56, 12);
    texts.forEach((text, index) => {
      write(ctx, text, x, COVERS.top + 50 + index * TITLE.line, wide, style, 28);
    });
    write(ctx, shortDuration(ms), x, hours, wide, { size: 50, colour: colours.text, headline: true }, 30);
  };
  top.forEach((game, rank) => {
    const x = LEFT + rank * pitch;
    drawCover(ctx, game, x, colours, pictures.get(game.id));
    const beside = x + COVERS.width + BESIDE;
    column(beside, width, titles[rank] ?? [], game.durationMs, colours.games[rank] ?? colours.text, title);
    write(ctx, percentText(game.percent), beside, hours + 44, width, {
      size: 34,
      colour: colours.muted,
      light: true,
    });
  });
  if (others) {
    column(RIGHT - OTHERS, OTHERS, last, others.durationMs, colours.games[TOP], {
      ...title,
      colour: colours.muted,
    });
  }
}

/** Cropped from its top edge, as everywhere in the app. */
function drawCover(
  ctx: CanvasRenderingContext2D,
  game: RankedGame,
  x: number,
  colours: CardColours,
  picture: CoverPicture | null | undefined,
) {
  const { top, width, height } = COVERS;
  ctx.save();
  ctx.beginPath();
  ctx.roundRect(x, top, width, height, 8);
  ctx.clip();
  ctx.fillStyle = colours.tile;
  ctx.fillRect(x, top, width, height);
  if (picture) {
    const scale = Math.max(width / picture.naturalWidth, height / picture.naturalHeight);
    const [w, h] = [width / scale, height / scale];
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(picture, (picture.naturalWidth - w) / 2, 0, w, h, x, top, width, height);
  } else if (picture === null) {
    dress(ctx, { size: 56, colour: colours.onTile, headline: true });
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(initials(game.name), x + width / 2, top + height / 2 + 4);
  }
  ctx.strokeStyle = colours.edge;
  ctx.lineWidth = 3;
  ctx.beginPath();
  ctx.roundRect(x, top, width, height, 8);
  ctx.stroke();
  ctx.restore();
}
