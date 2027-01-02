/** Draws the images of the setup, from the symbol of the app and its colours:
 *
 *  node release/images.mjs
 *
 *  Everything is computed here, without a browser nor a font: the same bytes come
 *  out on every PC, which `images.test.mjs` checks. Their sizes are those of the two
 *  boxes of NSIS, with its own font, at 100 % and 150 %. */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { MOTTO, NAME } from "./letters.mjs";

export const FOLDER = "src-tauri/installer/images";
export const SIZES = {
  "side-100.bmp": [164, 314],
  "side-150.bmp": [245, 483],
  "header-100.bmp": [150, 57],
  "header-150.bmp": [225, 88],
};

/** The dark side of `tokens.css`, and the two gradients of the symbol. */
export const COLORS = { canvas: "#090b11", text: "#f6f8ff", muted: "#a6b0c3", line: "#639dff", paper: "#ffffff" };
const ON_DARK = ["#aeedff", "#639dff", "#7974ff"];
const ON_LIGHT = ["#00a5ff", "#1259fa", "#3433ee"];

const symbol = () => /"(M8 53[^"]+)"/.exec(readFileSync("src/shell/symbol.ts", "utf8"))[1];
const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const between = (a, b, t) => a.map((value, i) => value + (b[i] - value) * t);
const clamp = (value) => Math.min(1, Math.max(0, value));

/** An outline as lists of points, one for each stroke of the pen. */
function points(path) {
  const strokes = [];
  let at = [0, 0];
  const curve = (...controls) => {
    const from = at;
    for (let step = 1; step <= 16; step++) {
      let level = [from, ...controls];
      while (level.length > 1) level = level.slice(1).map((to, i) => between(level[i], to, step / 16));
      strokes.at(-1).push((at = level[0]));
    }
  };
  for (const [, command, written] of path.matchAll(/([MLHVQCZ])([^A-Z]*)/g)) {
    const values = (written.match(/-?[\d.]+/g) ?? []).map(Number);
    const pair = (i) => [values[i], values[i + 1]];
    if (command === "M") strokes.push([(at = [values.shift(), values.shift()])]);
    // More points after an M are lines too.
    if (command === "M" || command === "L") for (let i = 0; i < values.length; i += 2) strokes.at(-1).push((at = pair(i)));
    if (command === "H") strokes.at(-1).push((at = [values[0], at[1]]));
    if (command === "V") strokes.at(-1).push((at = [at[0], values[0]]));
    if (command === "Q") for (let i = 0; i < values.length; i += 4) curve(pair(i), pair(i + 2));
    if (command === "C") for (let i = 0; i < values.length; i += 6) curve(pair(i), pair(i + 2), pair(i + 4));
  }
  return strokes;
}

/** How far a point is from a broken line. */
function distance(x, y, line) {
  let nearest = Infinity;
  for (let i = 1; i < line.length; i++) {
    const [[ax, ay], [bx, by]] = [line[i - 1], line[i]];
    const [dx, dy] = [bx - ax, by - ay];
    const t = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1));
    const [ox, oy] = [x - ax - t * dx, y - ay - t * dy];
    nearest = Math.min(nearest, ox * ox + oy * oy);
  }
  return Math.sqrt(nearest);
}

function canvas(width, height, background) {
  const pixels = Array.from({ length: width * height }, () => rgb(background));
  /** `paint` gives how much of a pixel is covered, and in which colour. */
  const each = (paint) => {
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const [cover, color] = paint(x + 0.5, y + 0.5);
        if (cover > 0) pixels[y * width + x] = between(pixels[y * width + x], color, cover);
      }
    }
  };
  return {
    each,
    symbol(left, top, size, colors) {
      const scale = size / 64;
      const [line] = points(symbol());
      const [first, middle, last] = colors.map(rgb);
      each((x, y) => {
        const [u, v] = [(x - left) / scale, (y - top) / scale];
        const along = clamp((u - 5 + (v - 4)) / 110);
        const color = along < 0.55 ? between(first, middle, along / 0.55) : between(middle, last, (along - 0.55) / 0.45);
        return [clamp((3 - distance(u, v, line)) * scale + 0.5), color];
      });
    },
    /** Letters, standing on `bottom`. Sixteen lines in each pixel, and the exact
     *  part of it that each one covers. */
    letters(path, left, bottom, size, color) {
      const ROWS = 16;
      const strokes = points(path).map((stroke) =>
        stroke.map(([x, y]) => [left + (x * size) / 1000, bottom + (y * size) / 1000]),
      );
      const covered = new Float64Array(width * height);
      for (let row = 0; row < height * ROWS; row++) {
        const y = (row + 0.5) / ROWS;
        const crossings = [];
        for (const stroke of strokes) {
          stroke.forEach(([bx, by], i) => {
            const [ax, ay] = stroke.at(i - 1);
            if (ay <= y === by <= y) return;
            crossings.push([ax + ((y - ay) * (bx - ax)) / (by - ay), by > ay ? 1 : -1]);
          });
        }
        crossings.sort(([a], [b]) => a - b);
        let turns = 0;
        crossings.forEach(([x, turn], i) => {
          turns += turn;
          const end = crossings[i + 1]?.[0];
          if (turns === 0 || end === undefined) return;
          for (let column = Math.floor(x); column < Math.min(width, end); column++) {
            const part = Math.min(end, column + 1) - Math.max(x, column);
            covered[Math.floor(y) * width + column] += Math.max(0, part) / ROWS;
          }
        });
      }
      const ink = rgb(color);
      each((x, y) => [clamp(covered[Math.floor(y) * width + Math.floor(x)]), ink]);
    },
    /** 24 bits, from the bottom up, each line on a multiple of 4 bytes: what NSIS
     *  and Windows read without question. */
    bitmap() {
      const line = Math.ceil((width * 3) / 4) * 4;
      const file = Buffer.alloc(54 + line * height);
      file.write("BM");
      file.writeUInt32LE(file.length, 2);
      file.writeUInt32LE(54, 10);
      file.writeUInt32LE(40, 14);
      file.writeInt32LE(width, 18);
      file.writeInt32LE(height, 22);
      file.writeUInt16LE(1, 26);
      file.writeUInt16LE(24, 28);
      file.writeUInt32LE(line * height, 34);
      pixels.forEach((color, i) => {
        const at = 54 + (height - 1 - Math.floor(i / width)) * line + (i % width) * 3;
        color.forEach((value, channel) => file.writeUInt8(Math.round(value), at + 2 - channel));
      });
      return file;
    },
  };
}

/** The empreinte of the side image: lines at equal distances of one triangle. They
 *  follow each other without ever crossing nor touching, down to the centre. */
export const RINGS = { first: 7, step: 9, width: 1.1, count: 9 };
/** How far each point is from the triangle, 0 inside, in pixels of the 100 % image. */
function rings(x, y) {
  const triangle = [[-7, -12], [14, 0], [-7, 12], [-7, -12]];
  const inside = triangle.slice(1).every(([bx, by], i) => {
    const [ax, ay] = triangle[i];
    return (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0;
  });
  return inside ? 0 : distance(x, y, triangle);
}

function side(width, height) {
  const image = canvas(width, height, COLORS.canvas);
  // The unit: a pixel at 100 %. Windows makes the box a little taller at 150 %.
  const u = width / SIZES["side-100.bmp"][0];
  const line = rgb(COLORS.line);
  const [cx, cy] = [width * 0.53, height * 0.77];
  image.each((x, y) => {
    const far = rings((x - cx) / u, (y - cy) / u);
    const ring = Math.max(0, Math.min(RINGS.count - 1, Math.round((far - RINGS.first) / RINGS.step)));
    const off = Math.abs(far - RINGS.first - ring * RINGS.step) * u;
    const strength = 0.62 * (1 - ring / RINGS.count);
    return [clamp((RINGS.width * u) / 2 - off + 0.5) * strength, line];
  });
  const left = 18 * u;
  image.symbol(left - 5 * u * 0.84, 24 * u, 54 * u, ON_DARK);
  image.letters(NAME, left, 108 * u, 25 * u, COLORS.text);
  MOTTO.forEach((words, i) => image.letters(words, left, (128 + 16 * i) * u, 12 * u, COLORS.muted));
  return image.bitmap();
}

function header(width, height) {
  const image = canvas(width, height, COLORS.paper);
  const size = height * 0.72;
  image.symbol(width - size - height * 0.2, (height - size) / 2, size, ON_LIGHT);
  return image.bitmap();
}

export const draw = (name) => (name.startsWith("side") ? side : header)(...SIZES[name]);

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  mkdirSync(FOLDER, { recursive: true });
  for (const name of Object.keys(SIZES)) writeFileSync(join(FOLDER, name), draw(name));
  console.log(`${Object.keys(SIZES).length} images in ${FOLDER}.`);
}
