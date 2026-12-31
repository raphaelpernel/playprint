import { useCallback, useEffect, useState } from "react";
import {
  chooseBackup,
  inspectBackup,
  readSafetyCopy,
  readUnreadableFiles,
  type Inspected,
  type Overview,
} from "../api";
import { Icon } from "../icons";
import { Setting } from "../ui/Setting";
import { useTask } from "../ui/useTask";
import { CompareBackup, EraseData } from "./DataDialogs";
import { Part } from "./Part";
import { useSave } from "./useSave";

export function Data(props: {
  overview: Overview;
  /** A backup has just taken the place of data that could not be read. */
  recovered: boolean;
  /** Every choice of the screen has to be read again. */
  onRestored: () => void;
  onErased: () => void;
}) {
  const { overview } = props;
  const save = useSave();
  const reading = useTask();
  const [found, setFound] = useState<Inspected>();
  const [restored, setRestored] = useState(props.recovered);
  const [erasing, setErasing] = useState(false);
  const [copy, setCopy] = useState<string | null>(null);
  const busy = save.busy || reading.busy;

  const [aside, setAside] = useState<string | null>(null);
  const readCopy = useCallback(() => {
    void readSafetyCopy().then(setCopy, () => undefined);
    void readUnreadableFiles().then(setAside, () => undefined);
  }, []);
  useEffect(readCopy, [readCopy]);

  const inspect = (path: string) =>
    void reading.run(
      () => inspectBackup(path),
      (summary) => setFound(summary),
    );
  const clear = () => {
    save.forget();
    setRestored(false);
  };
  const choose = async () => {
    if (busy) return;
    const path = await chooseBackup();
    if (!path) return;
    clear();
    inspect(path);
  };

  return (
    <>
      <Part id="part-data" title="Tes données">
        <Setting
          title="Sauvegarder"
          error={save.error && `${save.error} Aucune sauvegarde existante n’a été touchée.`}
          control={
            <button
              type="button"
              id="save-data"
              className="button"
              aria-disabled={busy}
              onClick={() => {
                if (busy) return;
                clear();
                void save.start();
              }}
            >
              Sauvegarder
            </button>
          }
        >
          <p className="setting-about">
            Un seul fichier avec tes jeux, tes heures, tes réglages et les images que tu as
            choisies.
          </p>
          <p className="setting-about setting-private">
            <Icon name="lock" size={16} />
            <span>
              Garde ce fichier pour toi : il peut contenir des noms de dossiers de ce PC. Ce
              n’est pas une image à partager.
            </span>
          </p>
          <p className="saved path" role="status">
            {save.busy && <span className="going">Sauvegarde en cours…</span>}
            {save.saved && `Sauvegardé dans ${save.saved}`}
          </p>
        </Setting>

        <Setting
          title="Restaurer"
          error={reading.error && `${reading.error} Tes données n’ont pas changé.`}
          control={
            <button
              type="button"
              id="restore-data"
              className="button"
              aria-disabled={busy}
              onClick={() => void choose()}
            >
              Choisir une sauvegarde
            </button>
          }
        >
          <p className="setting-about">
            Remplace tout ce que Playprint garde sur ce PC. Tu vois ce que contient le fichier
            avant de décider.
          </p>
          <p className="saved" role="status">
            {reading.busy && <span className="going">Vérification du fichier…</span>}
            {restored && "Tes données sont restaurées."}
            {restored && !overview.active && " Le suivi n’est pas activé."}
          </p>
          {aside && (
            <p className="setting-about">
              Les fichiers qui ne pouvaient pas être lus sont gardés ici :{" "}
              <span className="path">{aside}</span>
            </p>
          )}
          {copy && (
            <div className="safety-copy">
              <p className="setting-about">
                Tes données d’avant la dernière restauration sont gardées ici :{" "}
                <span className="path">{copy}</span>
              </p>
              <button
                type="button"
                id="restore-copy"
                className="link"
                aria-disabled={busy}
                onClick={() => {
                  if (busy) return;
                  clear();
                  inspect(copy);
                }}
              >
                Revenir à cette copie
              </button>
            </div>
          )}
        </Setting>
      </Part>

      <Part id="part-erase" title="Tout effacer">
        <Setting
          title="Effacer mes données"
          control={
            <button
              type="button"
              id="erase-data"
              className="button danger-outline"
              aria-disabled={busy}
              onClick={() => {
                if (busy) return;
                clear();
                setErasing(true);
              }}
            >
              Effacer mes données
            </button>
          }
        >
          <p className="setting-about">
            Tes heures, tes jeux et tes réglages disparaissent de ce PC, et Playprint revient à
            son premier lancement.
          </p>
        </Setting>
      </Part>

      {found && (
        <CompareBackup
          overview={overview}
          backup={found}
          onClose={() => setFound(undefined)}
          onDone={() => {
            setRestored(true);
            readCopy();
            props.onRestored();
          }}
        />
      )}
      {erasing && (
        <EraseData
          overview={overview}
          onClose={() => setErasing(false)}
          onErased={props.onErased}
        />
      )}
    </>
  );
}
