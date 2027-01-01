import { useState, type MouseEvent } from "react";

/** Each text of the file begins with a bar and the names it comes with. */
const BLOCK = /\n\n(?=-{78}\n[^\n])/;

/** The notices of what is compiled in. Very long: read when asked for. */
export function OtherLicences() {
  const [blocks, setBlocks] = useState<string[]>();
  const show = async (event: MouseEvent<HTMLElement>) => {
    const texts = event.currentTarget.closest<HTMLElement>(".licences");
    const { default: all } = await import("../../public/licences/Third-party-notices.txt?raw");
    // The button leaves: the texts take the focus, and the keys that scroll them.
    texts?.focus({ preventScroll: true });
    setBlocks(all.trim().split(BLOCK));
  };
  return (
    <section>
      <h3>Les autres composants</h3>
      {blocks ? (
        blocks.map((block, place) => (
          <pre key={place} lang="en" className="licence-block">
            {block}
          </pre>
        ))
      ) : (
        <button type="button" id="other-licences" className="button" onClick={show}>
          Afficher les licences
        </button>
      )}
    </section>
  );
}
