import { useEffect, useState, type ReactNode } from "react";
import {
  cancelUpdate,
  dismissUpdate,
  downloadUpdate,
  installUpdate,
  postponeUpdate,
  setUpdateCheck,
  type Update,
} from "../api";
import { Icon, type IconName } from "../icons";
import { useKeptFocus } from "../ui/useKeptFocus";
import { Notes, Progress } from "./Progress";
import { rereadUpdate, useUpdate } from "./updates";
import { FIRST_NOTES, hasMoreNotes, phaseText, stripOf, type Strip } from "./updateText";

/** Longer than a double click. */
const SECOND_CLICK_MS = 700;

/** Quiet, under the screens: it covers nothing and moves nothing already read. */
export function UpdateStrip(props: {
  /** A game runs, even behind this window. */
  playing: boolean;
  /** Réglages is open: it already shows the updates. */
  settings: boolean;
  /** The Rewind fills the window. */
  away: boolean;
  /** Opens the part "Mises à jour" of Réglages. */
  onDetails: () => void;
}) {
  const update = useUpdate();
  const strip = stripOf(update, props);
  const [failure, setFailure] = useState("");
  // Its buttons come right under those of the Rewind: the end of a double click on
  // "Partager" must not start an update.
  const { away } = props;
  const [wasAway, setWasAway] = useState(away);
  const [isHeld, setIsHeld] = useState(false);
  if (wasAway !== away) {
    setWasAway(away);
    setIsHeld(!away);
  }
  useEffect(() => {
    if (!isHeld) return;
    const over = setTimeout(() => setIsHeld(false), SECOND_CLICK_MS);
    return () => clearTimeout(over);
  }, [isHeld]);
  useKeptFocus(".update-strip", ".update-strip", ".content");

  const act = (action: () => Promise<unknown>) => () => {
    setFailure("");
    action().catch((reason: unknown) => setFailure(String(reason)));
  };

  return (
    <>
      <p className="sr-only" role="status">
        {update && strip && said(update, strip)}
      </p>
      {update && strip && (
        <section
          className="update-strip"
          aria-label="Mise à jour de Playprint"
          tabIndex={-1}
          inert={isHeld}
        >
          <Content
            update={update}
            strip={strip}
            failure={failure}
            act={act}
            onDetails={props.onDetails}
          />
        </section>
      )}
    </>
  );
}

const said = (update: Update, strip: Strip) =>
  strip === "offer" || strip === "work" ? phaseText(update) : "";

function Content(props: {
  update: Update;
  strip: Strip;
  failure: string;
  act: (action: () => Promise<unknown>) => () => void;
  onDetails: () => void;
}) {
  const { update, strip, act } = props;
  const { phase, offer, outcome } = update;
  const failure = props.failure || (strip === "offer" ? update.failure : null);
  switch (strip) {
    case "tell": {
      const answer = (on: boolean) =>
        act(() => setUpdateCheck(on).then(rereadUpdate));
      return (
        <Row
          icon="info"
          title="Playprint peut vérifier s’il existe une nouvelle version"
          failure={failure}
          actions={
            <>
              <button type="button" id="update-no" className="button plain" onClick={answer(false)}>
                Ne pas vérifier
              </button>
              <button type="button" id="update-yes" className="button" onClick={answer(true)}>
                D’accord
              </button>
            </>
          }
        >
          <p>
            Il le demande à GitHub au démarrage, puis une fois par jour, sans rien dire de
            toi ni de tes jeux. Rien ne s’installe sans ton clic. Tu peux changer d’avis
            dans Réglages.
          </p>
        </Row>
      );
    }
    case "updated":
    case "notInstalled":
      return (
        <Row
          icon={strip === "updated" ? "check" : "alert"}
          tone={strip}
          title={
            strip === "updated"
              ? `Playprint est à jour : version ${outcome?.version}`
              : `Playprint ${outcome?.version} n’a pas été installé`
          }
          failure={failure}
          actions={
            <button
              type="button"
              id="update-close"
              className="button"
              onClick={act(dismissUpdate)}
            >
              Fermer
            </button>
          }
        >
          <p>
            {strip === "updated"
              ? "Tes heures et tes réglages sont là."
              : "Cette version continue de fonctionner, et tes heures sont là. Tu peux réessayer depuis Réglages."}
          </p>
        </Row>
      );
    case "work":
      return (
        <Row
          icon="refresh"
          title={phaseText(update)}
          failure={failure}
          actions={
            phase.kind === "downloading" && (
              <button
                type="button"
                id="update-cancel"
                className="button"
                onClick={act(cancelUpdate)}
              >
                Annuler
              </button>
            )
          }
        >
          {phase.kind === "downloading" ? (
            <Progress phase={phase} />
          ) : (
            <p>Playprint se ferme un instant, puis se rouvre.</p>
          )}
        </Row>
      );
    case "offer": {
      const ready = phase.kind === "ready";
      const notes = offer?.notes ?? [];
      return (
        <Row
          icon="refresh"
          title={phaseText(update)}
          failure={failure}
          actions={
            <>
              <button
                type="button"
                id="update-later"
                className="button plain"
                onClick={act(postponeUpdate)}
              >
                Plus tard
              </button>
              <button
                type="button"
                id="update-now"
                className="button primary"
                onClick={act(ready ? installUpdate : downloadUpdate)}
              >
                {ready ? "Installer" : "Mettre à jour"}
              </button>
            </>
          }
        >
          {update.cancelled && <p>Téléchargement annulé. Rien n’a changé.</p>}
          {!failure && !update.cancelled && (
            <>
              <Notes notes={notes.slice(0, FIRST_NOTES)} />
              {hasMoreNotes(notes) && (
                <button type="button" className="link" onClick={props.onDetails}>
                  Voir toutes les nouveautés
                </button>
              )}
            </>
          )}
        </Row>
      );
    }
  }
}

function Row(props: {
  icon: IconName;
  tone?: Strip;
  title: string;
  failure: string | null;
  children: ReactNode;
  actions: ReactNode;
}) {
  return (
    <>
      <span className="update-icon" data-tone={props.tone}>
        <Icon name={props.icon} />
      </span>
      <div className="update-words">
        <h2>{props.title}</h2>
        {props.children}
        {props.failure && (
          <p className="failure-text" role="alert">
            {props.failure}
          </p>
        )}
      </div>
      <div className="update-actions">{props.actions}</div>
    </>
  );
}
