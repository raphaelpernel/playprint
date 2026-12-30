/** Also in `crates/playprint-core/src/tracker.rs`, which has the last word. */
export const LONGEST = 30;

const letters = new Intl.Segmenter("fr", { granularity: "grapheme" });

/** What the eye counts: a flag or a family is one. */
export const lengthOf = (name: string) => [...letters.segment(name.trim())].length;

/** The first of them, in capitals where the script has some. */
export function initialOf(name: string): string {
  const [first] = letters.segment(name.trim());
  return (first?.segment ?? "").toLocaleUpperCase("fr-FR");
}
