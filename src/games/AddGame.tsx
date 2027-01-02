import { useRef, useState, type FormEvent } from "react";
import {
  addGame,
  checkFile,
  chooseExe,
  readOpenWindows,
  type Game,
  type OpenWindows,
} from "../api";
import { nameFromPath } from "../format";
import { proposeName } from "../gameText";
import { Icon } from "../icons";
import { Dialog } from "../ui/Dialog";
import { FileList } from "../ui/FileList";
import { useTask } from "../ui/useTask";

/** Which program, then which name, then "Ajouter". */
export function AddGame(props: {
  games: Game[];
  /** Whether anything is counted yet. */
  active: boolean;
  onClose: () => void;
  /** What to announce. */
  onDone: (message: string) => void;
}) {
  /** Only while the player chooses: it is forgotten right after. */
  const [open, setOpen] = useState<OpenWindows>();
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [doing, setDoing] = useState("");
  const task = useTask();
  const nameField = useRef<HTMLInputElement>(null);

  const clear = () => {
    setOpen(undefined);
    setPath("");
    setName("");
  };

  const listWindows = () => {
    if (task.busy) return;
    clear();
    setDoing("Lecture des fenêtres ouvertes…");
    void task.run(readOpenWindows, setOpen);
  };

  const chooseFile = async () => {
    if (task.busy) return;
    const chosen = await chooseExe();
    if (!chosen) return;
    clear();
    setDoing("Vérification du fichier…");
    await task.run(
      () => checkFile(chosen),
      () => {
        setPath(chosen);
        setName(nameFromPath(chosen));
        requestAnimationFrame(() => nameField.current?.select());
      },
    );
  };

  const chooseWindow = (chosen: string) => {
    const window = open?.windows.find((window) => window.path === chosen);
    if (!window) return;
    setPath(chosen);
    setName(proposeName(window, props.games));
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!path) return;
    setDoing("Vérification du fichier…");
    void task.run(
      () => addGame(name, path),
      (detected) => {
        props.onDone(
          detected
            ? `${name.trim()} était déjà détecté : ce fichier est maintenant le sien.`
            : `${name.trim()} est ajouté. Son temps se compte dès que tu y joues${props.active ? "" : ", une fois le suivi activé"}.`,
        );
        props.onClose();
      },
    );
  };

  return (
    <Dialog title="Ajouter un jeu" onClose={props.onClose} className="wide-dialog">
      <form onSubmit={submit}>
        <p>Quel programme est ton jeu ?</p>
        <div className="ways">
          <button
            type="button"
            id="add-open"
            aria-expanded={open !== undefined}
            onClick={listWindows}
          >
            <Icon name="window" size={24} />
            <span>
              <strong>Un jeu ouvert</strong>
              <span>Choisis parmi les fenêtres du moment</span>
            </span>
          </button>
          <button type="button" id="add-file" onClick={() => void chooseFile()}>
            <Icon name="file" size={24} />
            <span>
              <strong>Un fichier .exe</strong>
              <span>Cherche-le sur ton PC</span>
            </span>
          </button>
        </div>
        {open &&
          (open.windows.length > 0 ? (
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
            <p>
              Aucune fenêtre à proposer. Lance ton jeu, reviens ici, puis réessaie.
            </p>
          ))}
        {open !== undefined && open.refused > 0 && (
          <p className="small">
            Windows refuse d’identifier {open.refused}{" "}
            {open.refused > 1 ? "fenêtres" : "fenêtre"}. Si ton jeu manque,
            choisis plutôt son fichier.
          </p>
        )}
        {path && (
          <div className="field">
            <label htmlFor="name">Nom du jeu</label>
            <input
              id="name"
              ref={nameField}
              value={name}
              onChange={(event) => setName(event.target.value)}
              maxLength={80}
              required
              autoComplete="off"
              aria-invalid={task.error !== ""}
              aria-describedby="add-path add-error"
            />
            <p id="add-path" className="small path">
              {path}
            </p>
          </div>
        )}
        <p id="add-error" className="failure-text" role="alert">
          {task.error}
        </p>
        <p role="status">{task.busy && doing}</p>
        <div className="dialog-end">
          <button
            type="button"
            className="button"
            onClick={task.busy ? task.cancel : props.onClose}
          >
            {task.busy ? "Ne plus attendre" : "Annuler"}
          </button>
          {path && (
            <button className="button primary" aria-disabled={task.busy}>
              Ajouter
            </button>
          )}
        </div>
      </form>
    </Dialog>
  );
}
