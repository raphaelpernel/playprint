import { useState } from "react";
import { refreshGames, type Overview } from "../api";
import { sourceLine } from "../gameText";
import { Icon } from "../icons";
import { Dialog } from "../ui/Dialog";

/** What the last detection found in each store, and the button to start again. */
export function Stores(props: { overview: Overview; onClose: () => void }) {
  const [error, setError] = useState("");
  const { detecting, sources } = props.overview;

  const refresh = () => {
    // Not disabled meanwhile: the button would lose the keyboard focus.
    if (detecting) return;
    setError("");
    refreshGames().catch((reason: unknown) => setError(String(reason)));
  };

  return (
    <Dialog title="Jeux installés" onClose={props.onClose}>
      <p>
        Playprint lit les fichiers de Steam, d’Epic Games et de Battle.net sur ce PC,
        sans les modifier. Un jeu trouvé ne compte rien tant que tu n’y joues pas.
      </p>
      <div role="status" className="stores">
        {detecting ? (
          <p>Recherche en cours…</p>
        ) : (
          <ul>
            {sources.map((source) => (
              <li key={source.source} data-attention={needsAttention(source.state)}>
                <Icon name={needsAttention(source.state) ? "alert" : "desktop"} />
                <span>{sourceLine(source)}</span>
              </li>
            ))}
          </ul>
        )}
      </div>
      <p className="failure-text" role="alert">
        {error}
      </p>
      <div className="dialog-end">
        <button type="button" className="button" onClick={props.onClose}>
          Fermer
        </button>
        <button
          type="button"
          id="refresh"
          data-first
          className="button primary"
          aria-disabled={detecting}
          onClick={refresh}
        >
          <Icon name="refresh" />
          Actualiser
        </button>
      </div>
    </Dialog>
  );
}

export const needsAttention = (state: Overview["sources"][number]["state"]) =>
  state === "partial" || state === "unreadable" || state === "unsaved";
