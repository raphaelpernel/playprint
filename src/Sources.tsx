import { useState } from "react";
import { refreshGames, type SourceRow } from "./api";
import { sourceLine } from "./gameText";

export function Sources(props: { sources: SourceRow[]; detecting: boolean }) {
  const [error, setError] = useState("");

  const refresh = () => {
    // Not disabled meanwhile: the button would lose the keyboard focus.
    if (props.detecting) return;
    setError("");
    refreshGames().catch((reason: unknown) => setError(String(reason)));
  };

  return (
    <section aria-labelledby="sources">
      <h2 id="sources">Jeux installés</h2>
      <p>
        Playprint lit les fichiers de Steam, d’Epic Games et de Battle.net sur ce
        PC, sans les modifier. Un jeu trouvé ne compte rien tant que tu n’y joues
        pas.
      </p>
      <div className="actions after">
        <button
          type="button"
          id="refresh"
          aria-disabled={props.detecting}
          onClick={refresh}
        >
          Actualiser
        </button>
      </div>
      <div role="status" className="after">
        {props.detecting ? (
          <p>Recherche en cours…</p>
        ) : (
          <ul className="lines">
            {props.sources.map((source) => (
              <li key={source.source}>{sourceLine(source)}</li>
            ))}
          </ul>
        )}
      </div>
      <p className="error" role="alert">
        {error}
      </p>
    </section>
  );
}
