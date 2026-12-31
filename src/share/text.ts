/** Text on a canvas: it never leaves the width it is given. */
export type Measure = (text: string) => number;

const letters = new Intl.Segmenter("fr", { granularity: "grapheme" });
/** What the eye counts: an emoji is never cut in two. */
const split = (text: string) => [...letters.segment(text)].map(({ segment }) => segment);

/** The text, or its beginning and "…". */
export function cut(text: string, width: number, measure: Measure): string {
  if (measure(text) <= width) return text;
  const parts = split(text);
  while (parts.length > 0) {
    parts.pop();
    const short = `${parts.join("").trimEnd()}…`;
    if (measure(short) <= width) return short;
  }
  return "";
}

/** The largest size that fits, between the two. */
export function fit(
  largest: number,
  smallest: number,
  width: number,
  measureAt: (size: number) => number,
): number {
  let size = largest;
  while (size > smallest && measureAt(size) > width) size = Math.max(smallest, size - 1);
  return size;
}

/** Cut between words on `lines` lines at most, "…" at the end of the last one if
 *  something is missing. A word longer than a line is cut where it has to be. */
export function wrap(text: string, width: number, lines: number, measure: Measure): string[] {
  const words = text.trim().split(/[ \t\r\n]+/);
  const done: string[] = [];
  let line = "";
  while (words.length > 0) {
    const word = words[0] ?? "";
    const longer = line ? `${line} ${word}` : word;
    if (done.length === lines - 1) {
      return [...done, cut([longer, ...words.slice(1)].join(" "), width, measure)];
    }
    if (measure(longer) <= width) {
      line = longer;
      words.shift();
      continue;
    }
    if (!line) {
      const parts = split(word);
      while (line.length === 0 || measure(line + (parts[0] ?? "")) <= width) {
        const next = parts.shift();
        if (next === undefined) break;
        line += next;
      }
      words[0] = parts.join("");
      if (!words[0]) words.shift();
    }
    done.push(line);
    line = "";
  }
  return line ? [...done, line] : done;
}
