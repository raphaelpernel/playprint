import { expect, test } from "vitest";
import tokens from "./styles/tokens.css?raw";

const HEX = "#[0-9a-f]{6}";
const colours = new Map<string, [string, string]>();
for (const [, name = "", light = "", dark = ""] of tokens.matchAll(
  new RegExp(`--([\\w-]+): light-dark\\((${HEX}), (${HEX})\\);`, "g"),
)) {
  colours.set(name, [light, dark]);
}
for (const [, name = "", both = ""] of tokens.matchAll(
  new RegExp(`--([\\w-]+): (${HEX});`, "g"),
)) {
  if (!name.startsWith("logo")) colours.set(name, [both, both]);
}

function luminance(hex: string): number {
  const [red = 0, green = 0, blue = 0] = [1, 3, 5].map((at) => {
    const value = parseInt(hex.slice(at, at + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(front: string, back: string, theme: 0 | 1): number {
  const [one, two] = [front, back].map((name) => {
    const colour = colours.get(name);
    if (!colour) throw new Error(`No such colour: ${name}`);
    return luminance(colour[theme]);
  }) as [number, number];
  return (Math.max(one, two) + 0.05) / (Math.min(one, two) + 0.05);
}

/** Every pair the page draws on a solid colour, except the text over the picture
 *  of the overview: that one depends on its pixels. */
const TEXT: [string, string[]][] = [
  ["text", ["canvas", "sidebar", "panel", "tracking", "control", "control-hover", "picker", "picker-active", "hover"]],
  ["text-body", ["canvas", "sidebar", "panel", "tracking", "picker", "hover", "control"]],
  ["text-muted", ["canvas", "sidebar", "tracking", "panel", "hover"]],
  ["text", ["nav-active"]],
  ["text-body", ["nav-active"]],
  ["on-danger", ["danger", "danger-hover"]],
  ["danger", ["canvas", "hover"]],
  ["art-muted", ["art-panel"]],
  ["action", ["canvas", "sidebar", "panel", "tracking", "nav-active"]],
  ["nav-active-text", ["nav-active"]],
  ["on-primary", ["primary", "primary-hover"]],
  ["unit", ["canvas"]],
  ["waiting", ["tracking"]],
  ["playing", ["panel", "canvas", "tracking"]],
  ["paused", ["tracking", "canvas"]],
  ["waiting", ["canvas"]],
  ["error", ["tracking", "canvas", "sidebar", "panel"]],
  ["art-text", ["art", "art-panel"]],
  ["art-playing", ["art-panel"]],
  ["art-on-control", ["art-control"]],
  ["on-close-hover", ["close-hover"]],
  ["card-text", ["card"]],
  ["card-muted", ["card"]],
  ["card-unit", ["card"]],
  ["art-text", ["card-tile"]],
];
const GRAPHICS: [string, string[]][] = [
  ["series-1", ["canvas", "panel"]],
  ["series-2", ["canvas", "panel"]],
  ["series-3", ["canvas", "panel"]],
  ["series-others", ["canvas", "panel"]],
  ["focus", ["canvas", "sidebar", "panel", "tracking", "picker", "nav-active"]],
  ["border-strong", ["canvas", "panel"]],
  ["primary", ["canvas", "sidebar", "nav-active", "track"]],
  ["on-primary", ["primary"]],
  ["action", ["control", "hover"]],
  ["playing", ["control", "sidebar"]],
  ["paused", ["panel", "sidebar"]],
  ["text-muted", ["control"]],
  ["art-icon", ["art-panel"]],
  ["card-symbol", ["card"]],
  ["card-1", ["card"]],
  ["card-2", ["card"]],
  ["card-3", ["card"]],
  ["card-others", ["card"]],
  ["card-quiet", ["card"]],
];

const pairs = (list: [string, string[]][], least: number) =>
  list.flatMap(([front, backs]) =>
    backs.flatMap((back) =>
      ([0, 1] as const).map(
        (theme) => [front, back, theme === 0 ? "light" : "dark", least, theme] as const,
      ),
    ),
  );

test.each([...pairs(TEXT, 4.5), ...pairs(GRAPHICS, 3)])(
  "%s on %s in %s is at least %d",
  (front, back, _name, least, theme) => {
    expect(contrast(front, back, theme)).toBeGreaterThanOrEqual(least);
  },
);

/** On the page of a game, a veil of the page colour lies over the picture. The
 *  worst one it can meet is white all over, or black all over. */
const veil = (name: string) =>
  Number(tokens.match(new RegExp(`--${name}: (\\d+)%`))?.[1]) / 100;

function throughVeil(front: string, name: string, picture: number, theme: 0 | 1) {
  const mixed = [1, 3, 5].map((at) => {
    const page = parseInt((colours.get("canvas")?.[theme] ?? "").slice(at, at + 2), 16);
    return Math.round(page * veil(name) + picture * (1 - veil(name)))
      .toString(16)
      .padStart(2, "0");
  });
  colours.set("mixed", [`#${mixed.join("")}`, `#${mixed.join("")}`]);
  return contrast(front, "mixed", theme);
}

test.each([
  ["text", "veil-text", 4.5],
  ["text-body", "veil-text", 4.5],
  ["action", "veil-text", 3],
  ["text-body", "veil-bar", 4.5],
] as const)("%s through %s stays readable on any picture", (front, name, least) => {
  for (const theme of [0, 1] as const) {
    for (const picture of [0, 255]) {
      expect(throughVeil(front, name, picture, theme)).toBeGreaterThanOrEqual(least);
    }
  }
});
