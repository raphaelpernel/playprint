import { useState } from "react";
import { cancelRestore, chooseBackup, inspectBackup, type Inspected } from "../api";
import { useTask } from "../ui/useTask";
import { CompareBackup } from "./DataDialogs";

/** Beside what says that the data cannot be read: a backup can take its place. */
export function Recover({ onRecovered }: { onRecovered: () => void }) {
  const task = useTask();
  const [found, setFound] = useState<Inspected>();
  const [back, setBack] = useState(false);

  const choose = async () => {
    if (task.busy) return;
    const path = await chooseBackup();
    if (!path) return;
    setBack(false);
    void task.run(
      () => inspectBackup(path),
      (backup) => {
        if (backup.currentUnreadable) return setFound(backup);
        // Rust could open it this time: nothing is to be replaced.
        void cancelRestore();
        setBack(true);
      },
    );
  };

  return (
    <div className="recover">
      <button
        type="button"
        id="recover-data"
        className="button primary"
        aria-disabled={task.busy}
        onClick={() => void choose()}
      >
        Choisir une sauvegarde
      </button>
      <p role="status">
        {task.busy && "Vérification du fichier…"}
        {back && "Tes données sont à nouveau lisibles. Rien n’a été remplacé."}
      </p>
      <p className="failure-text" role="alert">
        {task.error && `${task.error} Rien n’a été remplacé.`}
      </p>
      {found && (
        <CompareBackup
          overview={undefined}
          backup={found}
          onClose={() => setFound(undefined)}
          onDone={onRecovered}
        />
      )}
    </div>
  );
}
