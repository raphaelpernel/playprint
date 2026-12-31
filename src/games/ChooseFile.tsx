import { useEffect, useState } from "react";
import {
  changeFile,
  checkFile,
  chooseExe,
  chooseGameFile,
  readGameFiles,
  type Game,
} from "../api";
import { question } from "../gameText";
import { Icon } from "../icons";
import { Dialog } from "../ui/Dialog";
import { FileList } from "../ui/FileList";
import { useTask } from "../ui/useTask";

/** Asks which file of a detected game is the game. */
export function ChooseFile(props: {
  game: Game;
  /** Whether anything is counted yet. */
  active: boolean;
  onClose: () => void;
  /** What to announce. */
  onDone: (message: string) => void;
}) {
  const { game, onClose, onDone } = props;
  const [files, setFiles] = useState<string[]>();
  const [chosen, setChosen] = useState("");
  const [unread, setUnread] = useState("");
  const task = useTask();

  useEffect(() => {
    let expected = true;
    readGameFiles(game.id).then(
      (found) => {
        if (!expected) return;
        setFiles(found);
        setChosen((found.length === 1 && found[0]) || "");
      },
      (reason: unknown) => {
        if (!expected) return;
        setFiles([]);
        setUnread(String(reason));
      },
    );
    return () => {
      expected = false;
    };
  }, [game.id]);

  const done = () => {
    onDone(
      props.active
        ? `${game.name} est suivi à partir de maintenant.`
        : `${game.name} sera compté une fois le suivi activé.`,
    );
    onClose();
  };
  const confirm = () =>
    task.run(async () => {
      if (!chosen) throw "Choisis d’abord un fichier dans la liste.";
      await chooseGameFile(game.id, chosen);
    }, done);
  const other = async () => {
    const path = await chooseExe();
    if (!path) return;
    await task.run(async () => {
      await checkFile(path);
      await changeFile(game.id, path);
    }, done);
  };

  return (
    <Dialog title={`Quel fichier est ${game.name} ?`} onClose={onClose}>
      <p>{question(game)}</p>
      {files === undefined ? (
        <p role="status">Lecture du dossier du jeu…</p>
      ) : files.length > 0 ? (
        <FileList
          legend={`Fichiers de ${game.name}`}
          name={`file-${game.id}`}
          choices={files.map((file) => ({ value: file, title: file }))}
          chosen={chosen}
          onChoose={setChosen}
        />
      ) : (
        !unread && (
          <p>
            Aucun programme de ce dossier ne ressemble au jeu. Cherche-le avec « Un
            autre fichier .exe ».
          </p>
        )
      )}
      <button type="button" className="button quiet-button" onClick={() => void other()}>
        <Icon name="file" />
        Un autre fichier .exe
      </button>
      <p className="failure-text" role="alert">
        {task.error || unread}
      </p>
      <p role="status">{task.busy && "Vérification du fichier…"}</p>
      <div className="dialog-end">
        <button type="button" className="button" onClick={onClose}>
          Annuler
        </button>
        {files !== undefined && files.length > 0 && (
          <button
            type="button"
            className="button primary"
            aria-disabled={task.busy}
            onClick={() => void confirm()}
          >
            C’est ce fichier
          </button>
        )}
      </div>
    </Dialog>
  );
}
