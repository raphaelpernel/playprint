const SIGNATURE = [137, 80, 78, 71, 13, 10, 26, 10];
/** The size, the pixels and how to read their colours. Everything else could say
 *  something about the PC, the program or the moment. */
const KEPT = new Set(["IHDR", "PLTE", "tRNS", "sRGB", "IDAT", "IEND"]);

interface Chunk {
  name: string;
  start: number;
  end: number;
}

function chunks(png: Uint8Array): Chunk[] {
  const view = new DataView(png.buffer, png.byteOffset, png.byteLength);
  if (SIGNATURE.some((byte, index) => png[index] !== byte)) throw new Error("Not a PNG.");
  const found: Chunk[] = [];
  let start = SIGNATURE.length;
  while (start < png.length) {
    if (start + 12 > png.length) throw new Error("Not a whole PNG.");
    const end = start + 12 + view.getUint32(start);
    if (end > png.length) throw new Error("Not a whole PNG.");
    const name = String.fromCharCode(...png.subarray(start + 4, start + 8));
    found.push({ name, start, end });
    start = end;
    if (name === "IEND") break;
  }
  return found;
}

export const chunkNames = (png: Uint8Array) => chunks(png).map(({ name }) => name);

/** The same picture without anything else, nor what may follow its end. */
export function onlyPicture(png: Uint8Array): Uint8Array<ArrayBuffer> {
  const kept = chunks(png).filter(({ name }) => KEPT.has(name));
  const parts = [png.subarray(0, SIGNATURE.length), ...kept.map(({ start, end }) => png.subarray(start, end))];
  const clean = new Uint8Array(parts.reduce((sum, { length }) => sum + length, 0));
  let at = 0;
  for (const part of parts) {
    clean.set(part, at);
    at += part.length;
  }
  return clean;
}
