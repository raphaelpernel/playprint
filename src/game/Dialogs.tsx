import { useState, type FormEvent } from "react";
import { changeFile, checkFile, chooseExe, renameGame, type Game } from "../api";
import { Icon } from "../icons";
import { Dialog } from "../ui/Dialog";
import { useTask } from "../ui/useTask";

interface Props {
  game: Game;
  onClose: () => void;
  /** What to announce. */
  onDone: (message: string) => void;
}

export function Rename({ game, onClose, onDone }: Props) {
  const [name, setName] = useState(game.name);
  const task = useTask();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    void task.run(
      () => renameGame(game.id, name),
      () => {
        onDone(`Ce jeu s’appelle maintenant ${name.trim()}.`);
        onClose();
      },
    );
  };
  return (
    <Dialog title="Renommer le jeu" onClose={onClose}>
      <form onSubmit={submit}>
        <div className="field">
          <label htmlFor="new-name">Nom du jeu</label>
          <input
            id="new-name"
            data-first
            value={name}
            onFocus={(event) => event.target.select()}
            onChange={(event) => setName(event.target.value)}
            maxLength={80}
            required
            autoComplete="off"
            aria-invalid={task.error !== ""}
            aria-describedby="rename-error"
          />
          <p className="small">
            Seul le nom dans Playprint change. « Actualiser » ne le remplacera pas.
          </p>
        </div>
        <p id="rename-error" className="failure-text" role="alert">
          {task.error}
        </p>
        <div className="dialog-end">
          <button type="button" className="button" onClick={onClose}>
            Annuler
          </button>
          <button className="button primary" aria-disabled={task.busy}>
            Renommer
          </button>
        </div>
      </form>
    </Dialog>
  );
}

export function ChangeFile({ game, onClose, onDone }: Props) {
  const task = useTask();
  const choose = async () => {
    if (task.busy) return;
    const path = await chooseExe();
    if (!path) return;
    await task.run(
      async () => {
        await checkFile(path);
        await changeFile(game.id, path);
      },
      () => {
        onDone(`Le fichier de ${game.name} est modifié. Ses heures sont conservées.`);
        onClose();
      },
    );
  };
  return (
    <Dialog title="Modifier le fichier" onClose={onClose}>
      <p>
        {game.state === "launcher"
          ? `Ce programme est un launcher : Playprint ne le compte pas. Choisis celui de ${game.name} :`
          : `Playprint compte le temps de ${game.name} quand ce programme est au premier plan :`}
      </p>
      <p className="path current-path">{game.path}</p>
      <p className="small">Tes heures déjà comptées sont conservées.</p>
      <p className="failure-text" role="alert">
        {task.error}
      </p>
      <p role="status">{task.busy && "Vérification du fichier…"}</p>
      <div className="dialog-end">
        <button
          type="button"
          className="button"
          onClick={task.busy ? task.cancel : onClose}
        >
          {task.busy ? "Ne plus attendre" : "Annuler"}
        </button>
        <button
          type="button"
          id="choose-file"
          data-first
          className="button primary"
          aria-disabled={task.busy}
          onClick={() => void choose()}
        >
          <Icon name="file" />
          Choisir un fichier .exe
        </button>
      </div>
    </Dialog>
  );
}
