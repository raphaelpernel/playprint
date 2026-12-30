import { useState, type FormEvent } from "react";
import {
  addGame,
  chooseExe,
  readOpenWindows,
  type Game,
  type OpenWindows,
} from "./api";
import { FileList } from "./FileList";
import { nameFromPath } from "./format";
import { proposeName } from "./gameText";

export function AddGame({ games }: { games: Game[] }) {
  /** Only while the player chooses: it is forgotten right after. */
  const [open, setOpen] = useState<OpenWindows>();
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [added, setAdded] = useState("");

  async function run(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    setAdded("");
    try {
      await action();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  const clear = () => {
    setOpen(undefined);
    setPath("");
    setName("");
  };

  const chooseFile = () =>
    run(async () => {
      const chosen = await chooseExe();
      if (!chosen) return;
      setOpen(undefined);
      setPath(chosen);
      setName(nameFromPath(chosen));
    });

  const listWindows = () =>
    run(async () => {
      clear();
      setOpen(await readOpenWindows());
    });

  const chooseWindow = (chosen: string) => {
    const window = open?.windows.find((window) => window.path === chosen);
    if (!window) return;
    setPath(chosen);
    setName(proposeName(window, games));
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      const detected = await addGame(name, path);
      setAdded(
        detected
          ? `${name.trim()} était déjà détecté : ce fichier est maintenant le sien.`
          : `${name.trim()} est ajouté.`,
      );
      clear();
    });
  };

  return (
    <section aria-labelledby="add">
      <h2 id="add">Ajouter un jeu</h2>
      <form onSubmit={submit}>
        <div className="actions">
          <button
            type="button"
            id="add-open"
            aria-expanded={open !== undefined}
            onClick={() => void listWindows()}
          >
            Ajouter un jeu ouvert
          </button>
          <button type="button" id="add-file" onClick={() => void chooseFile()}>
            Choisir un fichier .exe
          </button>
          {(open || path) && (
            <button type="button" onClick={clear}>
              Annuler
            </button>
          )}
        </div>
        {open && (
          <>
            {open.windows.length > 0 ? (
              <FileList
                legend="Quelle fenêtre est ton jeu ?"
                name="window"
                choices={open.windows.map((window) => ({
                  value: window.path,
                  title: window.helper
                    ? `${window.title} (lanceur ou boutique)`
                    : window.title,
                  // The file first: the end of a long path is cut.
                  detail: `${nameFromPath(window.path)}.exe · ${window.path}`,
                }))}
                chosen={path}
                onChoose={chooseWindow}
              />
            ) : (
              <p className="after">
                Aucune fenêtre à proposer. Lance ton jeu, reviens ici, puis
                réessaie.
              </p>
            )}
            {open.refused > 0 && (
              <p className="after">
                Windows refuse d’identifier {open.refused}{" "}
                {open.refused > 1 ? "fenêtres" : "fenêtre"}. Si ton jeu manque,
                utilise « Choisir un fichier .exe ».
              </p>
            )}
          </>
        )}
        {path && (
          <>
            <p className="path">{path}</p>
            <label htmlFor="name">Nom du jeu</label>
            <div className="row">
              <input
                id="name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                maxLength={80}
                required
                aria-invalid={error !== ""}
                aria-describedby="add-error"
              />
              <button className="primary" disabled={busy}>
                Ajouter
              </button>
            </div>
          </>
        )}
        <p id="add-error" className="error" role="alert">
          {error}
        </p>
        <p className="done" role="status">
          {added}
        </p>
      </form>
    </section>
  );
}
