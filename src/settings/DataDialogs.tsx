import { useState } from "react";
import { cancelRestore, eraseData, restoreData, type Inspected, type Overview } from "../api";
import { lastDay, localDay, shortDuration } from "../format";
import { openSession } from "../timer";
import { Dialog } from "../ui/Dialog";
import { Notice } from "../ui/Notice";
import { useTask } from "../ui/useTask";
import { heldNow, heldText, lossText, madeAt, WAITING, type Held } from "./dataText";
import { useSave } from "./useSave";

/** What the file holds beside what is there now, before anything changes. */
export function CompareBackup(props: {
  /** Not there when it cannot be read. */
  overview: Overview | undefined;
  backup: Inspected;
  onClose: () => void;
  onDone: () => void;
}) {
  const { overview, backup } = props;
  const task = useTask();
  const [opened] = useState(() => localDay(Date.now()));
  const today = overview?.today ?? opened;
  const now = overview && !backup.currentUnreadable ? heldNow(overview) : undefined;
  const loss = now ? lossText(now, backup) : "";
  const lines: [string, (held: Held) => string][] = [
    ["Temps de jeu", ({ totalMs }) => shortDuration(totalMs)],
    ["Sessions", ({ sessions }) => String(sessions)],
    ["Jeux joués", ({ games }) => String(games)],
    [
      "Dernière partie",
      ({ lastUtcMs }) => (lastUtcMs === null ? "Aucune" : lastDay(lastUtcMs, today)),
    ],
  ];

  // Once it has started, there is nothing left to give up.
  const close = () => {
    if (task.busy) return;
    void cancelRestore();
    props.onClose();
  };
  const confirm = () =>
    void task.run(restoreData, () => {
      props.onDone();
      props.onClose();
    });

  return (
    <Dialog
      title="Remplacer tes données par cette sauvegarde ?"
      onClose={close}
      className="wide-dialog"
    >
      <p>Sauvegarde du {madeAt(backup.madeUtcMs)}.</p>
      <table className="compare">
        <thead>
          <tr>
            <td />
            <th scope="col">Maintenant</th>
            <th scope="col">Dans la sauvegarde</th>
          </tr>
        </thead>
        <tbody>
          {lines.map(([name, text], line) => (
            <tr key={name}>
              <th scope="row">{name}</th>
              {now ? (
                <td>{text(now)}</td>
              ) : (
                line === 0 && (
                  <td rowSpan={lines.length} className="compare-unreadable">
                    Tes données actuelles ne peuvent pas être lues.
                  </td>
                )
              )}
              <td>{text(backup)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {loss && (
        <Notice tone="check">
          <strong>{loss}</strong>
        </Notice>
      )}
      <p>
        <strong>La sauvegarde remplace tout, rien n’est fusionné :</strong> tes jeux, tes
        heures, tes réglages et tes images actuels laissent la place aux siens.
      </p>
      {now ? (
        <p>
          Une copie de tes données actuelles est gardée avant.
          {openSession(overview) && " La session en cours est d’abord terminée."} Le suivi, la
          pause et l’ouverture avec Windows restent réglés comme sur ce PC.
        </p>
      ) : (
        <p>
          Les fichiers illisibles ne sont pas supprimés : ils sont gardés à part. Le suivi
          sera arrêté, tu le relances avec «&nbsp;Activer le suivi&nbsp;».
        </p>
      )}
      <p className="failure-text" role="alert">
        {task.error}
        {task.error && !task.error.includes(WAITING) && " Tes données sont restées comme avant."}
      </p>
      <p role="status">{task.busy && "Restauration en cours…"}</p>
      <div className="dialog-end">
        <button
          type="button"
          data-first
          className="button"
          aria-disabled={task.busy}
          onClick={close}
        >
          Annuler
        </button>
        <button
          type="button"
          id="confirm-restore"
          className="button primary"
          // What was checked is only good once: a failure asks for the file again.
          aria-disabled={task.busy || task.error !== ""}
          onClick={() => {
            if (!task.error) confirm();
          }}
        >
          Remplacer mes données
        </button>
      </div>
    </Dialog>
  );
}

export function EraseData(props: {
  overview: Overview;
  onClose: () => void;
  onErased: () => void;
}) {
  const task = useTask();
  const save = useSave();
  const busy = task.busy || save.busy;
  const close = () => {
    if (!busy) props.onClose();
  };
  const confirm = () => {
    if (busy) return;
    // This screen leaves with the data: what follows cannot depend on it.
    void task.run(() => eraseData().then(props.onErased));
  };

  return (
    <Dialog title="Effacer toutes tes données ?" onClose={close} className="wide-dialog">
      <p>
        <strong>{heldText(heldNow(props.overview))} disparaissent de ce PC.</strong> Ce n’est
        pas réversible.
      </p>
      <p>
        Partent aussi : ton pseudo, tes réglages, les images des jeux et toutes les copies
        gardées par Playprint. L’ouverture avec Windows est désactivée.
      </p>
      <p>
        Les sauvegardes que tu as enregistrées toi-même restent où elles sont.
      </p>
      <p className="failure-text" role="alert">
        {task.error || save.error}
      </p>
      <p className="path" role="status">
        {task.busy && "Effacement…"}
        {save.busy && "Sauvegarde en cours…"}
        {save.saved && !task.busy && (
          <span className="saved">Sauvegardé dans {save.saved}</span>
        )}
      </p>
      <div className="dialog-end">
        <button
          type="button"
          id="save-first"
          className="button plain save-first"
          aria-disabled={busy}
          onClick={() => {
            if (!busy) void save.start();
          }}
        >
          Sauvegarder d’abord
        </button>
        <button
          type="button"
          data-first
          className="button"
          aria-disabled={busy}
          onClick={close}
        >
          Annuler
        </button>
        <button
          type="button"
          id="confirm-erase"
          className="button danger"
          aria-disabled={busy}
          onClick={confirm}
        >
          Tout effacer
        </button>
      </div>
    </Dialog>
  );
}
