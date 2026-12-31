import { onCoversChanged, readCovers, type Art } from "./api";
import { live } from "./ui/live";
import { same } from "./ui/same";

const art = live<ReadonlyMap<number, Art>>(new Map());

/** Rows that did not change stay the same objects, so nothing is drawn again. */
export function merge(known: ReadonlyMap<number, Art>, rows: Art[]) {
  return new Map(
    rows.map((row) => [row.gameId, same(known.get(row.gameId), row)]),
  );
}

/** Reads the pictures now and at each change. A failure leaves the initials. */
export function followCovers() {
  const read = () =>
    void readCovers().then(
      (rows) => art.set(merge(art.get(), rows)),
      () => undefined,
    );
  read();
  return onCoversChanged(read);
}

/** Of every game. */
export const useAllArt = () => art.use((all) => all);

export const useArt = (game: number | undefined) =>
  art.use((all) => (game === undefined ? undefined : all.get(game)));
