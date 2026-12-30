import { useState } from "react";
import { changeFile, chooseExe, chooseGameFile, readGameFiles, type Game } from "./api";
import { FileList } from "./FileList";
import { question } from "./gameText";

/** Asks which file of a detected game is the game. */
export function ChooseFile(props: {
  game: Game;
  run: (action: () => Promise<string>) => Promise<void>;
}) {
  const { game, run } = props;
  const [files, setFiles] = useState<string[]>();
  const [chosen, setChosen] = useState("");
  const done = `${game.name} est suivi à partir de maintenant.`;

  const show = () =>
    run(async () => {
      const found = await readGameFiles(game.id);
      setFiles(found);
      setChosen((found.length === 1 && found[0]) || "");
      return "";
    });

  const confirm = () =>
    run(async () => {
      if (!chosen) throw "Choisis d’abord un fichier dans la liste.";
      await chooseGameFile(game.id, chosen);
      return done;
    });

  const other = () =>
    run(async () => {
      const path = await chooseExe();
      if (!path) return "";
      await changeFile(game.id, path);
      return done;
    });

  return (
    <div className="question">
      <p>{question(game)}</p>
      {files === undefined ? (
        <button
          type="button"
          className="primary"
          aria-label={`Choisir le fichier de ${game.name}`}
          onClick={() => void show()}
        >
          Choisir le fichier
        </button>
      ) : (
        <>
          {files.length > 0 ? (
            <FileList
              legend={`Quel fichier est ${game.name} ?`}
              name={`file-${game.id}`}
              choices={files.map((file) => ({ value: file, title: file }))}
              chosen={chosen}
              onChoose={setChosen}
            />
          ) : (
            <p>
              Aucun programme de ce dossier ne ressemble au jeu. Cherche-le avec
              « Un autre fichier .exe ».
            </p>
          )}
          <div className="actions">
            {files.length > 0 && (
              <button type="button" className="primary" onClick={() => void confirm()}>
                C’est ce fichier
              </button>
            )}
            <button type="button" onClick={() => void other()}>
              Un autre fichier .exe
            </button>
          </div>
        </>
      )}
    </div>
  );
}
