import { useEffect, useLayoutEffect, useState, useSyncExternalStore } from "react";
import {
  cancelImage,
  chooseImagePlace,
  copyImage,
  saveImage,
  type Overview,
  type Period,
} from "../api";
import { hourText, localDay } from "../format";
import { Icon } from "../icons";
import { openSession } from "../timer";
import { Notice } from "../ui/Notice";
import { Card, COMING } from "./Card";
import { Choices } from "./Choices";
import { cardFile } from "./file";
import { Maker, type Left, type Making, type State } from "./maker";
import { useCard } from "./useCard";
import { emptyText, fileName } from "./words";

const makeImages = () =>
  new Maker({
    file: async (request) => new Uint8Array(await (await cardFile(request)).arrayBuffer()),
    copy: copyImage,
    place: chooseImagePlace,
    save: saveImage,
    cancel: cancelImage,
  });

/** Turns the period of Aperçu, or a year of the Rewind, into an image. Nothing is sent: it goes to the
 *  clipboard or to a file, on a click. */
export function ShareScreen(props: {
  overview: Overview;
  period: Period;
  /** Where the way back leads. */
  from: "Aperçu" | "Rewind";
  onBack: () => void;
}) {
  const { overview, period } = props;
  const card = useCard(period, overview.nickname);
  const { request, ready, waiting, failure } = card;
  const [maker] = useState(makeImages);
  const images = useSyncExternalStore(maker.subscribe, maker.read);

  // Before the next paint: an image must not outlive the card it was made from.
  useLayoutEffect(() => {
    maker.follow(ready);
    if (!ready && !waiting) maker.stop();
  }, [maker, ready, waiting]);
  useEffect(() => () => maker.leave(), [maker]);

  const empty = request && emptyText(request.figures);
  const impossible = !waiting && !ready;
  const why = failure ? "La carte n’a pas pu être préparée." : (empty?.detail ?? "");
  const blocked = {
    "aria-disabled": impossible,
    "aria-describedby": impossible ? "share-said" : undefined,
  };

  // The same place and the same size, whether it can be drawn or not.
  const drawn =
    request && !card.covered ? (
      <Card request={request} stale={card.stale} />
    ) : (
      <div className="share-card" data-card={card.theme} role="img" aria-label={COMING} />
    );

  return (
    <div className="page share">
      <header className="share-top">
        <button type="button" id="back" className="back" onClick={props.onBack}>
          <Icon name="back" />
          {props.from}
        </button>
        <h1>Partage</h1>
        <p className="share-private">
          <Icon name="lock" size={18} />
          Playprint n’envoie rien : tu colles l’image où tu veux.
        </p>
      </header>
      <div className="share-columns">
        <section className="share-see" aria-label="Ta carte" aria-busy={waiting}>
          <div className="share-frame">
            {failure ? (
              <Notice
                tone="error"
                action={
                  <button type="button" className="button" onClick={card.refresh}>
                    Réessayer
                  </button>
                }
              >
                {failure}
              </Notice>
            ) : (
              drawn
            )}
          </div>
          {card.card && (
            <Taken
              takenUtcMs={card.card.takenUtcMs}
              totalMs={card.card.totalMs}
              running={card.card.running !== null && !card.hidden.has(card.card.running)}
              overview={overview}
              onRefresh={card.refresh}
            />
          )}
          {request && !empty && (
            <figure className="share-small" aria-hidden="true">
              <figcaption>À la taille de Discord</figcaption>
              {drawn}
            </figure>
          )}
        </section>
        <section className="share-side" aria-label="Choix et image">
          {card.card && card.choice && (
            <Choices
              games={card.card.games}
              hidden={card.hidden}
              onHidden={card.hide}
              choice={card.choice}
              onChoice={card.choose}
              name={card.name}
              onName={card.rename}
            />
          )}
          {card.unkept && (
            <p className="failure-text small" role="alert" title={card.unkept}>
              Ce choix n’a pas pu être gardé pour tes prochaines cartes.
            </p>
          )}
          <div className="share-do">
            <button
              type="button"
              id="copy-image"
              className="button primary"
              {...blocked}
              onClick={() => !impossible && maker.copy()}
            >
              <Icon name="copy" />
              Copier l’image
            </button>
            <button
              type="button"
              id="save-image"
              className="button"
              {...blocked}
              onClick={() => {
                if (!impossible) void maker.save(request ? fileName(request.figures) : "Playprint.png");
              }}
            >
              <Icon name="save" />
              Enregistrer en PNG
            </button>
            <div className="share-said" id="share-said">
              <Said images={images} why={impossible ? why : ""} />
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}

/** What became of the image. The two places stay there, so that a screen reader
 *  tells what comes in them. */
function Said({ images: { now, left }, why }: { images: State; why: string }) {
  return (
    <>
      <div role="status">
        {why && <p>{why}</p>}
        <Now now={now} />
      </div>
      <div role="alert">
        {now.kind === "failed" && <p className="failure-text">{now.reason}</p>}
        {left.map((one, index) => (
          <p key={index} className="failure-text">
            {one.kind === "failed" ? one.reason : lateText(one)}
          </p>
        ))}
      </div>
    </>
  );
}

/** The whole path: two folders often have a file of the same name. */
const lateText = (one: Exclude<Left, { kind: "failed" }>) =>
  one.what === "copy"
    ? "C’est l’image d’avant qui a été copiée. Copie de nouveau."
    : `L’image d’avant est dans ${one.path}`;

function Now({ now }: { now: Making }) {
  const isCopy = "what" in now && now.what === "copy";
  switch (now.kind) {
    case "making":
      return <p className="going">{isCopy ? "Copie en cours…" : "Enregistrement en cours…"}</p>;
    case "stopping":
      return now.asked ? (
        <p className="going">La carte a changé : arrêt de l’image d’avant…</p>
      ) : (
        <p>
          La carte a changé, mais l’image d’avant n’a pas pu être arrêtée.{" "}
          {isCopy ? "Copie-la de nouveau avant de coller." : "Enregistre-la de nouveau."}
        </p>
      );
    case "unanswered":
      return (
        <p>
          Pas de réponse : l’image{now.changed && " d’avant"} a peut-être été{" "}
          {isCopy ? "copiée. Copie" : "enregistrée. Enregistre"} de nouveau.
        </p>
      );
    case "changed":
      return (
        <p>
          La carte a changé entre-temps : rien n’a été{" "}
          {isCopy ? "copié. Copie-la" : "enregistré. Enregistre-la"} de nouveau.
        </p>
      );
    case "copied":
      return (
        <p className="done">
          <Icon name="check" />
          <span>
            <strong>Image copiée</strong> · Colle-la dans Discord avec Ctrl+V
            {now.partly && ". Si certaines applications ne la voient pas, enregistre-la."}
          </span>
        </p>
      );
    case "saved":
      return (
        <p className="done">
          <Icon name="check" />
          <span>
            <strong>Image enregistrée</strong> · {now.path.split(/[\\/]/).at(-1)}
          </span>
        </p>
      );
    default:
      return null;
  }
}

/** The card does not move while the player chooses: this says until when it counts,
 *  and offers the newer time when there is some. */
function Taken(props: {
  takenUtcMs: number;
  totalMs: number;
  /** The card counts a session that was going on, of a game that it shows. */
  running: boolean;
  overview: Overview;
  onRefresh: () => void;
}) {
  const { takenUtcMs, overview } = props;
  const newer =
    openSession(overview) !== undefined ||
    overview.totalMs !== props.totalMs ||
    overview.today !== localDay(takenUtcMs);
  return (
    <p className="share-taken">
      <Icon name="clock" size={18} />
      <span>
        Chiffres arrêtés à {hourText(takenUtcMs)}
        {props.running && ", partie en cours comprise"}
      </span>
      {newer && (
        <button type="button" id="refresh-card" className="link" onClick={props.onRefresh}>
          Actualiser
        </button>
      )}
    </p>
  );
}
