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
import { Card } from "./Card";
import { Choices } from "./Choices";
import { cardFile } from "./file";
import { Maker, type Making } from "./maker";
import { useCard } from "./useCard";
import { emptyText, fileName } from "./words";

const makeImages = () =>
  new Maker({
    file: async (request) => new Uint8Array(await (await cardFile(request)).arrayBuffer()),
    copy: copyImage,
    place: chooseImagePlace,
    save: saveImage,
    cancel: (image) => void cancelImage(image).catch(() => undefined),
  });

/** Turns the period of Aperçu into an image. Nothing is sent: it goes to the
 *  clipboard or to a file, on a click. */
export function ShareScreen(props: {
  overview: Overview;
  period: Period;
  onBack: () => void;
}) {
  const { overview, period } = props;
  const card = useCard(period, overview.nickname);
  const { request, ready, waiting, failure } = card;
  const [maker] = useState(makeImages);
  const making = useSyncExternalStore(maker.subscribe, maker.read);

  // Before the next paint: an image must not outlive the card it was made from.
  useLayoutEffect(() => {
    maker.follow(ready);
    if (!ready && !waiting) maker.stop();
  }, [maker, ready, waiting]);
  useEffect(() => () => maker.stop(), [maker]);

  const empty = request && emptyText(request.figures);
  const impossible = !waiting && !ready;
  const why = failure ? "La carte n’a pas pu être préparée." : (empty?.detail ?? "");
  const blocked = {
    "aria-disabled": impossible,
    "aria-describedby": impossible ? "share-said" : undefined,
  };

  return (
    <div className="page share">
      <header className="share-top">
        <button type="button" id="back" className="back" onClick={props.onBack}>
          <Icon name="back" />
          Aperçu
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
            ) : request ? (
              <Card request={request} />
            ) : (
              <div className="share-card" data-card={card.theme} />
            )}
          </div>
          {card.card && (
            <Taken
              takenUtcMs={card.card.takenUtcMs}
              totalMs={card.card.totalMs}
              overview={overview}
              onRefresh={card.refresh}
            />
          )}
          {request && !empty && (
            <figure className="share-small" aria-hidden="true">
              <figcaption>À la taille de Discord</figcaption>
              <Card request={request} />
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
            <p className="failure-text small" role="alert">
              Ce choix vaut pour cette carte, mais il n’a pas pu être gardé pour les
              suivantes. {card.unkept}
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
              <Said making={making} why={impossible ? why : ""} />
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}

/** What became of the image. The two places stay there, so that a screen reader
 *  tells what comes in them. */
function Said({ making, why }: { making: Making; why: string }) {
  return (
    <>
      <div role="status">
        {why && <p>{why}</p>}
        {making.kind === "making" && (
          <p className="going">
            {making.what === "copy" ? "Copie en cours…" : "Enregistrement en cours…"}
          </p>
        )}
        {making.kind === "copied" && (
          <p className="done">
            <Icon name="check" />
            <span>
              <strong>Image copiée</strong> · Colle-la dans Discord avec Ctrl+V
            </span>
          </p>
        )}
        {making.kind === "saved" && (
          <p className="done">
            <Icon name="check" />
            <span>
              <strong>Image enregistrée</strong> · {making.path.split(/[\\/]/).at(-1)}
            </span>
          </p>
        )}
        {making.kind === "changed" && (
          <p>
            La carte a changé entre-temps : rien n’a été{" "}
            {making.what === "copy" ? "copié. Copie-la" : "enregistré. Enregistre-la"} de
            nouveau.
          </p>
        )}
      </div>
      <div role="alert">
        {making.kind === "failed" && <p className="failure-text">{making.reason}</p>}
        {making.kind === "late" && (
          <p className="failure-text">
            {making.what === "copy"
              ? "L’image copiée est celle d’avant ton changement. Copie-la de nouveau avant de coller."
              : "L’image enregistrée est celle d’avant ton changement. Enregistre-la de nouveau."}
          </p>
        )}
      </div>
    </>
  );
}

/** The card does not move while the player chooses: this says until when it counts,
 *  and offers the newer time when there is some. */
function Taken(props: {
  takenUtcMs: number;
  totalMs: number;
  overview: Overview;
  onRefresh: () => void;
}) {
  const { takenUtcMs, overview } = props;
  const playing = openSession(overview) !== undefined;
  const newer =
    playing ||
    overview.totalMs !== props.totalMs ||
    overview.today !== localDay(takenUtcMs);
  return (
    <p className="share-taken">
      <Icon name="clock" size={18} />
      <span>
        Chiffres arrêtés à {hourText(takenUtcMs)}
        {playing && ", partie en cours comprise"}
      </span>
      {newer && (
        <button type="button" id="refresh-card" className="link" onClick={props.onRefresh}>
          Actualiser
        </button>
      )}
    </p>
  );
}
