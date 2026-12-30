/** Pictures drawn for the preview, in place of real covers: none of them exists
 *  anywhere else. They cover what a real one can be: very light, very dark,
 *  busy, with its title printed at the top or at the foot, and wide. */
export type Scene =
  | "planet"
  | "islands"
  | "city"
  | "garden"
  | "rally"
  | "fort"
  | "tide"
  | "white"
  | "black"
  | "noise";

interface Size {
  width: number;
  height: number;
}
export const COVER: Size = { width: 600, height: 900 };
/** The shape of the pictures of Battle.net. */
export const SHORT_COVER: Size = { width: 600, height: 800 };
export const WIDE: Size = { width: 1920, height: 620 };

const random = (seed: number) => () =>
  (seed = (seed * 16807) % 2147483647) / 2147483647;

const defs = (from: string, to: string) =>
  `<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient></defs>`;
const sky = ({ width, height }: Size, from: string, to: string) =>
  `${defs(from, to)}<path fill="url(#g)" d="M0 0h${width}v${height}H0z"/>`;

/** A line of hills from edge to edge, down to the foot of the picture. */
function hills(size: Size, top: number, rise: number, fill: string, seed: number, step = 6) {
  const next = random(seed);
  const points = Array.from({ length: step + 1 }, (_, index) => {
    const x = (size.width * index) / step;
    return `${x.toFixed()},${(size.height * (top - rise * next())).toFixed()}`;
  });
  return `<path fill="${fill}" d="M0,${size.height} L${points.join(" L")} L${size.width},${size.height}z"/>`;
}

function dots(size: Size, count: number, fill: string, seed: number, most: number) {
  const next = random(seed);
  return Array.from({ length: count }, () => {
    const [x, y, r] = [next() * size.width, next() * size.height * 0.7, 0.6 + next() * most];
    return `<circle cx="${x.toFixed()}" cy="${y.toFixed()}" r="${r.toFixed(1)}" fill="${fill}"/>`;
  }).join("");
}

function draw(scene: Scene, size: Size): string {
  const { width: w, height: h } = size;
  // The subject: in the upper half of a cover, on the right of a wide picture.
  const [cx, cy, r] = w > h ? [w * 0.68, h * 0.42, h * 0.3] : [w * 0.52, h * 0.33, w * 0.27];
  switch (scene) {
    case "planet":
      return `${sky(size, "#0b1030", "#3a1d5c")}${dots(size, 90, "#cfd8ff", 11, 2.4)}
        <circle cx="${cx}" cy="${cy}" r="${r}" fill="#f0885a"/>
        <path d="M${cx - r},${cy} a${r},${r} 0 0 0 ${2 * r},0 a${r},${r * 0.55} 0 0 1 ${-2 * r},0" fill="#b5476a"/>
        <ellipse cx="${cx}" cy="${cy}" rx="${r * 1.75}" ry="${r * 0.42}" fill="none" stroke="#ffd9a0" stroke-width="${r * 0.09}" transform="rotate(-18 ${cx} ${cy})"/>
        <path d="M${cx - r * 0.98},${cy - r * 0.18} a${r},${r} 0 0 1 ${r * 1.9},${-r * 0.4} l${-r * 0.1},${r * 0.55}z" fill="#f0885a"/>
        ${hills(size, 0.86, 0.12, "#150b2b", 5, 9)}`;
    case "islands":
      return `${sky(size, "#59c7de", "#fdf0c8")}<circle cx="${cx + r}" cy="${cy * 0.7}" r="${r * 0.4}" fill="#fff8e0"/>
        <path d="M${cx - r * 1.4},${cy + r * 0.6} L${cx - r * 0.5},${cy - r * 0.7} L${cx},${cy} L${cx + r * 0.6},${cy - r * 1.1} L${cx + r * 1.5},${cy + r * 0.6} L${cx + r * 0.3},${cy + r * 1.5} L${cx - r * 0.5},${cy + r * 1.1}z" fill="#1f8f8a"/>
        <path d="M${cx + r * 0.6},${cy - r * 1.1} L${cx + r * 1.5},${cy + r * 0.6} L${cx + r * 0.3},${cy + r * 1.5} L${cx + r * 0.1},${cy + r * 0.4}z" fill="#12605f"/>
        <path d="M${cx - r * 0.5},${cy - r * 0.7} L${cx},${cy} L${cx - r * 0.3},${cy + r * 0.3}z" fill="#8fe0c8"/>
        ${hills(size, 0.8, 0.05, "#2f7fa8", 9, 8)}${hills(size, 0.88, 0.04, "#1c5a86", 3, 7)}`;
    case "city": {
      const next = random(21);
      const towers = Array.from({ length: Math.round(w / 62) }, (_, index) => {
        const x = index * 62;
        const top = h * (0.18 + next() * 0.45);
        const lights = Array.from({ length: Math.floor((h - top) / 26) }, (_, floor) =>
          [8, 26, 44]
            .filter(() => next() > 0.42)
            .map(
              (at) =>
                `<path fill="${next() > 0.8 ? "#ff5fa2" : "#ffd36b"}" d="M${x + at},${(top + 12 + floor * 26).toFixed()}h9v13h-9z"/>`,
            )
            .join(""),
        ).join("");
        return `<path fill="${index % 2 ? "#1b1440" : "#271a55"}" d="M${x},${top.toFixed()}h58v${h}h-58z"/>${lights}`;
      }).join("");
      return `${sky(size, "#3b1466", "#ff5d73")}<circle cx="${cx}" cy="${cy * 0.75}" r="${r * 0.8}" fill="#ffb35c"/>${towers}`;
    }
    case "garden": {
      const next = random(4);
      const leaves = Array.from({ length: w > h ? 9 : 5 }, (_, index) => {
        const x = (w * (index + 0.5)) / (w > h ? 9 : 5);
        const top = h * (0.3 + next() * 0.25);
        return `<path stroke="#5d9a55" stroke-width="10" d="M${x},${h}V${top}"/><ellipse cx="${x - 40}" cy="${top + 120}" rx="46" ry="20" fill="#8cc27c" transform="rotate(28 ${x - 40} ${top + 120})"/><ellipse cx="${x + 40}" cy="${top + 180}" rx="46" ry="20" fill="#76b36a" transform="rotate(-28 ${x + 40} ${top + 180})"/><circle cx="${x}" cy="${top}" r="52" fill="${["#ff9f7a", "#ffc65c", "#f27c98"][index % 3]}"/><circle cx="${x}" cy="${top}" r="20" fill="#fff6dd"/>`;
      }).join("");
      return `${sky(size, "#fffdf4", "#eef6dc")}${leaves}`;
    }
    case "rally":
      return `${sky(size, "#0a2740", "#f7a35b")}
        <path d="M0,${h * 0.14} C${w * 0.3},${h * 0.02} ${w * 0.6},${h * 0.32} ${w},${h * 0.08} V${h * 0.2} C${w * 0.6},${h * 0.42} ${w * 0.3},${h * 0.12} 0,${h * 0.26}z" fill="#3fd6a4" opacity=".75"/>
        ${hills(size, 0.62, 0.3, "#24506b", 8, 7)}${hills(size, 0.72, 0.16, "#12324a", 13, 9)}
        <path d="M0,${h * 0.7}H${w}V${h}H0z" fill="#e9eef3"/>
        <path d="M${cx - r * 0.2},${h * 0.7} h${r * 0.4} L${cx + r * 1.6},${h} H${cx - r * 1.6}z" fill="#39424f"/>
        <path d="M${cx - r * 0.75},${h * 0.72} l${r * 0.25},${-r * 0.4} h${r} l${r * 0.25},${r * 0.4} v${r * 0.42} h${-r * 1.5}z" fill="#e4362f"/>
        <path d="M${cx - r * 0.45},${h * 0.72} l${r * 0.14},${-r * 0.28} h${r * 0.62} l${r * 0.14},${r * 0.28}z" fill="#10202e"/>`;
    case "fort":
      return `${sky(size, "#d98a4e", "#5a2336")}${hills(size, 0.7, 0.16, "#7b3040", 6, 6)}
        <path d="M${cx - r},${h * 0.8} V${cy} h${r * 0.3} v${r * 0.2} h${r * 0.2} v${-r * 0.2} h${r * 0.2} V${cy - r * 0.8} h${r * 0.6} V${cy} h${r * 0.2} v${r * 0.2} h${r * 0.2} v${-r * 0.2} h${r * 0.3} V${h * 0.8}z" fill="#2a1020"/>
        <path d="M${cx - r * 0.12},${cy - r * 0.5} h${r * 0.24} v${r * 0.4} h${-r * 0.24}z" fill="#ffc266"/>
        ${hills(size, 0.84, 0.08, "#1a0a16", 2, 7)}`;
    case "tide":
      return `${sky(size, "#e8f3f6", "#7fb8c9")}${[0.3, 0.42, 0.54, 0.66, 0.78]
        .map(
          (top, index) =>
            `<path fill="${["#a9d6df", "#6fb4c8", "#3f8cab", "#23658a", "#123f61"][index]}" d="M0,${h * top} q${w * 0.125},${-h * 0.07} ${w * 0.25},0 t${w * 0.25},0 t${w * 0.25},0 t${w * 0.25},0 V${h}H0z"/>`,
        )
        .join("")}<circle cx="${cx}" cy="${h * 0.16}" r="${r * 0.42}" fill="#f26a4b"/>`;
    case "white":
      return `${sky(size, "#ffffff", "#ffffff")}<circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="#ededed" stroke-width="14"/>`;
    case "black":
      return `${sky(size, "#000000", "#000000")}<circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="#1a1a1a" stroke-width="14"/>`;
    case "noise": {
      const next = random(99);
      const inks = ["#ffffff", "#000000", "#ff2e63", "#08d9d6", "#f9ed69", "#6a2c70"];
      return (
        sky(size, "#888888", "#444444") +
        Array.from({ length: (w * h) / 1700 }, () => {
          const [x, y, a, b] = [next() * w, next() * h, 14 + next() * 60, 14 + next() * 60];
          return `<path fill="${inks[Math.floor(next() * inks.length)]}" d="M${x.toFixed()},${y.toFixed()}h${a.toFixed()}v${b.toFixed()}h${(-a).toFixed()}z"/>`;
        }).join("")
      );
    }
  }
}

function printed(title: string, size: Size, place: "top" | "foot", ink: string) {
  const words = title.toLocaleUpperCase("fr-FR").split(" ");
  const middle = Math.ceil(words.length / 2);
  const lines = [words.slice(0, middle).join(" "), words.slice(middle).join(" ")].filter(Boolean);
  const longest = Math.max(...lines.map((line) => line.length));
  const font = Math.min(96, (size.width * 1.35) / longest);
  const first = place === "top" ? size.height * 0.11 : size.height * 0.84;
  return lines
    .map(
      (line, index) =>
        `<text x="${size.width / 2}" y="${first + index * font}" text-anchor="middle" font-family="Georgia, serif" font-weight="700" font-size="${font}" fill="${ink}">${line.replace(/&/g, "&amp;")}</text>`,
    )
    .join("");
}

export function picture(
  scene: Scene,
  size: Size,
  title?: { text: string; place: "top" | "foot"; ink: string },
): string {
  const { width, height } = size;
  return `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${draw(scene, size)}${
      title ? printed(title.text, size, title.place, title.ink) : ""
    }</svg>`,
  )}`;
}
