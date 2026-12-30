import { useEffect, useState } from "react";
import {
  onOverviewChanged,
  readOverview,
  type Overview,
  type Status,
} from "./api";
import { AddGame } from "./AddGame";
import { CopyTestImage } from "./CopyTestImage";
import { formatDateTime, formatDuration, formatTime } from "./format";
import { Games } from "./Games";
import { PauseButton } from "./PauseButton";
import { Sources } from "./Sources";
import { statusDetail, statusTitle } from "./status";

export function App() {
  const [overview, setOverview] = useState<Overview>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    const refresh = () => {
      readOverview().then(
        (next) => {
          setOverview(next);
          setError(undefined);
        },
        (reason: unknown) => setError(String(reason)),
      );
    };
    refresh();
    const listening = onOverviewChanged(refresh);
    return () => {
      void listening.then((stop) => stop());
    };
  }, []);

  const status: Status | undefined = error
    ? { kind: "error", message: error }
    : overview?.status;

  return (
    <main>
      <h1>Playprint</h1>
      {status && <StatusLine status={status} />}
      {overview && !error && <PauseButton paused={overview.paused} />}
      {overview?.deniedUtcMs != null && status?.kind !== "unidentified" && (
        <p className="notice">
          <strong>Jeu non identifiable.</strong> À{" "}
          {formatTime(overview.deniedUtcMs)}, Windows a refusé d’indiquer quel
          programme était au premier plan. Si c’était un jeu, ce temps n’est pas
          compté : vérifie son fichier dans « Mes jeux », avec « Modifier le
          fichier ». Un jeu protégé peut rester incompatible.
        </p>
      )}
      {overview && (
        <Sources sources={overview.sources} detecting={overview.detecting} />
      )}
      <AddGame games={overview?.games ?? []} />
      {overview && <Games games={overview.games} />}
      {overview && <Sessions recent={overview.recent} />}
      <CopyTestImage />
    </main>
  );
}

function StatusLine({ status }: { status: Status }) {
  return (
    <div className={`status ${status.kind}`} role="status" aria-atomic="true">
      <strong>{statusTitle(status)}</strong>
      <span>{statusDetail(status)}</span>
    </div>
  );
}

function Sessions({ recent }: { recent: Overview["recent"] }) {
  return (
    <section aria-labelledby="sessions">
      <h2 id="sessions">Sessions récentes</h2>
      {recent.length === 0 ? (
        <p>Lance un de tes jeux pour voir ta première session.</p>
      ) : (
        <ul>
          {recent.map((session) => (
            <li key={session.id}>
              <div className="what">
                <strong>{session.game}</strong>
                <small>
                  {formatDateTime(session.startUtcMs)} à{" "}
                  {formatTime(session.endUtcMs)}
                </small>
              </div>
              <div className="amount">
                <strong>{formatDuration(session.durationMs)}</strong>
                {session.open && <small>en cours</small>}
                {!session.counted && (
                  <small>non comptée, moins de 30 s</small>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
