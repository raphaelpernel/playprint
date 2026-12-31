import { useRef, useState } from "react";
import { refreshGames } from "../api";

/** The search for installed games the player asks from "Jeux installés". The
 *  window closes at once, so what comes of it is held by the page: it stays
 *  after a change of screen. */
export function useRefresh() {
  const [asked, setAsked] = useState(false);
  const [error, setError] = useState("");
  const asking = useRef(false);

  const start = () => {
    if (asking.current) return;
    asking.current = true;
    setAsked(true);
    setError("");
    refreshGames()
      .catch((reason: unknown) => setError(String(reason)))
      .finally(() => (asking.current = false));
  };

  return { asked, error, start };
}

export type Refresh = ReturnType<typeof useRefresh>;
