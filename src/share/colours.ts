/** The colours of the card, read from the roles `--card-*` of `tokens.css`. The
 *  theme of the card is not always the one of the app: a hidden element with the
 *  wanted `color-scheme` lets the browser choose the side. */
export interface CardColours {
  back: string;
  text: string;
  muted: string;
  unit: string;
  symbol: string;
  /** Behind the initials, and what they are written in. */
  tile: string;
  onTile: string;
  /** Around a cover, so that a white one keeps its shape on a light card. */
  edge: string;
  /** The first three games, then all the others. */
  games: [string, string, string, string];
  /** The lines where nothing was played. */
  quiet: string;
}

export type CardTheme = "light" | "dark";

const read = new Map<CardTheme, CardColours>();

export function cardColours(theme: CardTheme): CardColours {
  const known = read.get(theme);
  if (known) return known;
  const probe = document.createElement("i");
  probe.hidden = true;
  probe.style.colorScheme = theme;
  document.body.append(probe);
  const role = (name: string) => {
    probe.style.color = `var(--${name})`;
    return getComputedStyle(probe).color;
  };
  const colours: CardColours = {
    back: role("card"),
    text: role("card-text"),
    muted: role("card-muted"),
    unit: role("card-unit"),
    symbol: role("card-symbol"),
    tile: role("card-tile"),
    onTile: role("art-text"),
    edge: role("art-border"),
    games: [role("card-1"), role("card-2"), role("card-3"), role("card-others")],
    quiet: role("card-quiet"),
  };
  probe.remove();
  read.set(theme, colours);
  return colours;
}

/** A colour as the eye orders it: half way between two of them is neither
 *  darker nor dirtier than both, which red, green and blue do not give. */
export type Lab = readonly [number, number, number];

const linear = (value: number) =>
  value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
const encoded = (value: number) =>
  value <= 0.0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - 0.055;

/** Takes "#0a2ed0" or "rgb(10, 46, 208)". */
export function toLab(colour: string): Lab {
  const parts = colour.startsWith("#")
    ? [1, 3, 5].map((at) => parseInt(colour.slice(at, at + 2), 16))
    : (colour.match(/[\d.]+/g) ?? []).map(Number);
  const [r = 0, g = 0, b = 0] = parts.slice(0, 3).map((part) => linear(part / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

export const mix = (from: Lab, to: Lab, part: number): Lab => [
  from[0] + (to[0] - from[0]) * part,
  from[1] + (to[1] - from[1]) * part,
  from[2] + (to[2] - from[2]) * part,
];

/** The red, green and blue of a colour, for `toCss`. */
export function toRgb([lightness, a, b]: Lab): string {
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const channel = (value: number) =>
    Math.round(255 * encoded(Math.min(1, Math.max(0, value))));
  return `${channel(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s)}, ${channel(
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
  )}, ${channel(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s)}`;
}

export const toCss = (rgb: string, alpha: number) => `rgba(${rgb}, ${alpha.toFixed(3)})`;
