import { useState, type FormEvent } from "react";
import { addGame, chooseExe } from "./api";
import { nameFromPath } from "./format";

export function AddGame() {
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [added, setAdded] = useState("");

  async function run(action: () => Promise<void>) {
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

  const choose = () =>
    run(async () => {
      const chosen = await chooseExe();
      if (chosen) {
        setPath(chosen);
        setName(nameFromPath(chosen));
      }
    });

  const submit = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      await addGame(name, path);
      setAdded(name.trim());
      setPath("");
      setName("");
    });
  };

  return (
    <section aria-labelledby="add">
      <h2 id="add">Ajouter un jeu</h2>
      <form onSubmit={submit}>
        <button type="button" onClick={() => void choose()} disabled={busy}>
          Choisir un fichier .exe
        </button>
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
          {added && `${added} est ajouté.`}
        </p>
      </form>
    </section>
  );
}
