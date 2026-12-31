import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { readRewind, type Overview, type Rewind as Data } from "../api";
import { ActivateButton } from "../ActivateButton";
import { statusDetail } from "../status";
import type { Hours } from "../share/shape";
import { Notice } from "../ui/Notice";
import { Drawing } from "./Drawing";
import { Sequence } from "./Sequence";

/** The figures come in a few milliseconds: so long means that something holds them. */
const PATIENCE_MS = 5_000;
const LATE = "Les chiffres tardent à venir. Réessaie dans un instant.";

/** Reads all the years once, then plays them. Without any, says how to get one. */
export function Rewind(props: {
  overview: Overview | undefined;
  /** Why the data cannot be read. */
  error: string | undefined;
  recover: ReactNode;
  /** Back from the card of this year. */
  year: number | undefined;
  onShare: (year: number) => void;
  onGames: () => void;
  onClose: () => void;
  /** Whether the views fill the window: nothing else speaks then. */
  onPlaying: (playing: boolean) => void;
}) {
  const { overview, error } = props;
  const [read, setRead] = useState<{ data?: Data; failure?: string }>({});
  /** Of the last question: an older answer is left out. */
  const turn = useRef(0);
  const ask = useCallback(() => {
    const mine = ++turn.current;
    const end = (next: { data?: Data; failure?: string }) => {
      if (mine !== turn.current) return;
      turn.current++;
      clearTimeout(patience);
      setRead(next);
    };
    const patience = setTimeout(() => end({ failure: LATE }), PATIENCE_MS);
    readRewind().then(
      (data) => end({ data }),
      (reason: unknown) => end({ failure: String(reason) }),
    );
    return () => {
      turn.current++;
      clearTimeout(patience);
    };
  }, []);
  useEffect(() => ask(), [ask]);
  const again = () => {
    setRead({});
    ask();
  };

  const { data } = read;
  if (data && data.years.length > 0) {
    return (
      <Sequence
        rewind={data}
        nickname={overview?.nickname ?? null}
        back={props.year}
        onShare={props.onShare}
        onClose={props.onClose}
        onPlaying={props.onPlaying}
      />
    );
  }
  const failure = error ?? read.failure;
  return (
    <div className="page rewind-page">
      <h1>Rewind</h1>
      {failure ? (
        <>
          <Notice
            tone="error"
            action={
              // Without readable data, the same question has the same answer.
              !error && (
                <button type="button" id="rewind-retry" className="button" onClick={again}>
                  Réessayer
                </button>
              )
            }
          >
            <strong>Ton Rewind n’a pas pu être préparé.</strong> {failure}
          </Notice>
          {error && props.recover}
        </>
      ) : data && overview ? (
        <Empty overview={overview} readMs={data.totalMs} onGames={props.onGames} onAgain={again} />
      ) : (
        <p className="rewind-coming" role="status">
          Ton Rewind se prépare…
        </p>
      )}
    </div>
  );
}

const NO_HOURS: Hours = {
  unit: "month",
  zones: Array.from({ length: 12 }, (_, month) => ({
    start: `2026-${String(month + 1).padStart(2, "0")}-01`,
    totalMs: 0,
    games: [],
  })),
  texture: [],
  totalMs: 0,
  outsideTwoDaysMs: 0,
};

function Empty(props: {
  overview: Overview;
  /** All that was counted when the years were read, though none can be shown. */
  readMs: number;
  onGames: () => void;
  onAgain: () => void;
}) {
  const { overview, readMs } = props;
  return (
    <section className="rewind-empty" aria-labelledby="rewind-empty">
      <div>
        {overview.status.kind === "inactive" ? (
          <>
            <h2 id="rewind-empty">Ton Rewind t’attend</h2>
            <p>Active d’abord le suivi. {statusDetail(overview.status)}</p>
            <ActivateButton />
          </>
        ) : overview.totalMs > readMs ? (
          // Played since that reading, so today: there is a year to show.
          <>
            <h2 id="rewind-empty">{readMs > 0 ? "Ton Rewind est prêt" : "Ta première session est là"}</h2>
            <p>Ton bilan et ton empreinte viennent de commencer.</p>
            <button type="button" id="rewind-start" className="button primary" onClick={props.onAgain}>
              Voir mon Rewind
            </button>
          </>
        ) : readMs > 0 ? (
          <>
            <h2 id="rewind-empty">Tes heures sont datées d’une année à venir</h2>
            <p>
              L’horloge de Windows a changé depuis. Tes heures sont gardées, et ton Rewind les montrera
              quand cette année arrivera. D’ici là, il commencera avec ta prochaine session.
            </p>
          </>
        ) : (
          <>
            <h2 id="rewind-empty">Ton Rewind t’attend</h2>
            <p>
              Lance un jeu reconnu par Playprint. Dès ta première session, ton année apparaît ici : tes
              heures, tes jeux et ton empreinte, qui se remplit mois après mois.
            </p>
            <button type="button" className="button primary" onClick={props.onGames}>
              Voir mes jeux
            </button>
          </>
        )}
      </div>
      <Drawing year={NO_HOURS} still />
    </section>
  );
}
