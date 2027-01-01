import playprint from "../../LICENSE?raw";
import icons from "../../public/licences/Appica-Icons-MIT.txt?raw";
import inter from "../../public/licences/Inter-OFL.txt?raw";
import grotesk from "../../public/licences/Space-Grotesk-OFL.txt?raw";
import updater from "../../public/licences/Tauri-Updater-MIT.txt?raw";
import { deleteCovers } from "../api";
import { Dialog } from "../ui/Dialog";
import { useTask } from "../ui/useTask";
import { OtherLicences } from "./OtherLicences";

export function DeleteCovers(props: {
  /** Whether Steam may be asked for them again. */
  download: boolean;
  onClose: () => void;
  onDone: () => void;
}) {
  const task = useTask();
  const confirm = () =>
    void task.run(deleteCovers, () => {
      props.onDone();
      props.onClose();
    });
  return (
    <Dialog title="Supprimer les images gardées ?" onClose={props.onClose}>
      <p>
        <strong>Les images que tu as choisies toi-même partent aussi.</strong> Il faudra
        les choisir à nouveau. Tes fichiers d’origine ne bougent pas.
      </p>
      <p>
        Les autres reviendront peu à peu, copiées depuis Steam et Battle.net sur ce PC
        {props.download ? " ou demandées à Steam." : "."} Tes jeux et tes heures ne
        changent pas.
      </p>
      <p className="failure-text" role="alert">
        {task.error}
      </p>
      <p role="status">{task.busy && "Suppression…"}</p>
      <div className="dialog-end">
        <button type="button" data-first className="button" onClick={props.onClose}>
          Annuler
        </button>
        <button
          type="button"
          id="confirm-delete-covers"
          className="button danger"
          aria-disabled={task.busy}
          onClick={confirm}
        >
          Supprimer les images
        </button>
      </div>
    </Dialog>
  );
}

const LICENCES = [
  ["Playprint", playprint],
  ["Inter, la police des textes", inter],
  ["Space Grotesk, la police des titres", grotesk],
  ["Appica Icons, les icônes", icons],
  ["Tauri Plugin Updater, les mises à jour", updater],
] as const;

export function Licences({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title="Licences" onClose={onClose} className="wide-dialog">
      <p>
        Playprint est libre, comme ses polices, ses icônes et ses composants. Voici leurs
        licences, en anglais.
      </p>
      <div className="licences" role="region" aria-label="Textes des licences" tabIndex={0}>
        {LICENCES.map(([name, text]) => (
          <section key={name}>
            <h3>{name}</h3>
            <pre lang="en">{text.trim()}</pre>
          </section>
        ))}
        <OtherLicences />
      </div>
      <div className="dialog-end">
        <button type="button" data-first className="button" onClick={onClose}>
          Fermer
        </button>
      </div>
    </Dialog>
  );
}
