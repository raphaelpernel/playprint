import type { CoverPicture } from "./drawCard";
import { loadCover } from "./pictures";

/** Each cover is loaded once for the screen and for the file: one that came too
 *  late for the screen must not appear in the image that leaves. */
export function shelf(load: typeof loadCover = loadCover) {
  const known = new Map<string, Promise<CoverPicture | null>>();
  return (addresses: string[]): Promise<CoverPicture | null> => {
    const key = addresses.join("\n");
    const before = known.get(key);
    if (before) return before;
    const picture = load(addresses);
    known.set(key, picture);
    return picture;
  };
}
