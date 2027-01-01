/** Longer than a double click. */
export const SECOND_CLICK_MS = 700;

/** A window that closes on a click leaves the second click of a double click to
 *  what was under it. That one is taken: `detail` counts the clicks of a series,
 *  by Windows' own delay, and the next new click, or any key, is untouched. */
export function swallowRestOfClick() {
  const kinds = ["mousedown", "click", "dblclick"] as const;
  const take = (event: MouseEvent) => {
    if (event.detail > 1) {
      // Also keeps the focus where it is, and no word gets selected.
      event.preventDefault();
      event.stopPropagation();
    } else if (event.type === "mousedown") {
      for (const kind of kinds) window.removeEventListener(kind, take, true);
    }
  };
  for (const kind of kinds) window.addEventListener(kind, take, true);
}
