import { drawCard, HEIGHT, WIDTH, type CardContent, type CoverPicture } from "./drawCard";
import { cardColours, type CardTheme } from "./colours";
import { TOP, type ShareFigures } from "./figures";
import { loadCover, needFonts } from "./pictures";
import { onlyPicture } from "./png";
import { emptyText } from "./words";

export interface CardRequest {
  figures: ShareFigures;
  theme: CardTheme;
  nickname: string | null;
  /** Where to find the cover of a game: see `coverAddresses`. */
  covers: (game: number) => string[];
  /** How a cover is loaded: the screen and the file share the same answers. */
  load?: ((addresses: string[]) => Promise<CoverPicture | null>) | undefined;
}

/** Draws the card in a canvas of its real size, whatever the scaling of Windows.
 *  The screen and the file both come from here. */
export function paint(
  canvas: HTMLCanvasElement,
  { figures, nickname, theme }: CardRequest,
  pictures: CardContent["pictures"],
) {
  if (canvas.width !== WIDTH) canvas.width = WIDTH;
  if (canvas.height !== HEIGHT) canvas.height = HEIGHT;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  drawCard(ctx, { figures, nickname, pictures, colours: cardColours(theme) });
}

/** The PNG to copy or to save, once the fonts and the covers are there. Fails
 *  with the words to show, also when there is nothing to put on the card. */
export async function cardFile(request: CardRequest): Promise<Blob> {
  const empty = emptyText(request.figures);
  if (empty) throw new Error(`${empty.title}. ${empty.detail}`);
  const top = request.figures.games.slice(0, TOP);
  const [pictures] = await Promise.all([
    Promise.all(
      top.map(async ({ id }): Promise<[number, CoverPicture | null]> => [
        id,
        await (request.load ?? loadCover)(request.covers(id)),
      ]),
    ),
    needFonts(),
  ]);
  const canvas = document.createElement("canvas");
  paint(canvas, request, new Map(pictures));
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
  if (!blob) throw new Error("L’image n’a pas pu être créée.");
  const png = onlyPicture(new Uint8Array(await blob.arrayBuffer()));
  return new Blob([png], { type: "image/png" });
}
