import { pictureAddress, type Art } from "../api";
import { FONTS, type CoverPicture } from "./drawCard";

/** A cover that does not answer must not hold the card back. */
const PATIENCE = 5000;

/** Where to look for the cover of a game, in order: the wide picture serves when
 *  there is no other one, as in the app. */
export function coverAddresses(art: Art | undefined): string[] {
  if (!art) return [];
  return (["cover", "wide"] as const).flatMap((kind) => {
    const picture = art[kind];
    return picture ? [pictureAddress(art.gameId, kind, picture)] : [];
  });
}

/** The first picture that can be shown, or null for the initials. */
export async function loadCover(
  addresses: string[],
  patience = PATIENCE,
): Promise<CoverPicture | null> {
  for (const address of addresses) {
    const picture = await loadOne(address, patience);
    if (picture) return picture;
  }
  return null;
}

function loadOne(address: string, patience: number): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const image = new Image();
    const timer = setTimeout(() => resolve(null), patience);
    const done = (found: boolean) => {
      clearTimeout(timer);
      resolve(found && image.naturalWidth > 0 && image.naturalHeight > 0 ? image : null);
    };
    image.onload = () => done(true);
    image.onerror = () => done(false);
    // Without this, a canvas that holds the picture could not be saved.
    image.crossOrigin = "anonymous";
    image.src = address;
  });
}

/** The fonts of the app, which a canvas does not ask for by itself. */
export async function loadFonts() {
  const found = await Promise.all(FONTS.map((font) => document.fonts.load(font)));
  if (found.some((faces) => faces.length === 0)) {
    throw new Error("Les polices de Playprint n’ont pas pu être chargées.");
  }
}
