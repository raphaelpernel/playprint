import { useSyncExternalStore } from "react";

const ASKED = "(prefers-reduced-motion: reduce)";

/** The player asked Windows for fewer animations. */
export const useStill = () =>
  useSyncExternalStore(
    (changed) => {
      const asked = matchMedia(ASKED);
      asked.addEventListener("change", changed);
      return () => asked.removeEventListener("change", changed);
    },
    () => matchMedia(ASKED).matches,
  );
