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
      {overview?.deniedUtcMs != null && (
        <p className="notice">
          Jeu non identifiable : à {formatTime(overview.deniedUtcMs)}, Windows a
          refusé d’indiquer quelle application était au premier plan. Si
          c’était un jeu, ce temps n’est pas compté.
        </p>
      )}
      <AddGame />
      {overview && <Games overview={overview} />}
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

function statusTitle(status: Status): string {
  switch (status.kind) {
    case "waiting":
      return "En attente";
    case "inGame":
      return `En jeu · ${status.game}`;
    case "error":
      return "Erreur";
  }
}

function statusDetail(status: Status): string {
  switch (status.kind) {
    case "waiting":
      return status.suspended
        ? `${status.suspended} est suspendu. La session continue si tu y reviens dans les 2 minutes.`
        : "Lance un jeu associé : le temps se compte quand il est au premier plan.";
    case "inGame":
      return "Le temps s’arrête quand tu passes sur une autre application.";
    case "error":
      return status.message;
  }
}

function Games({ overview }: { overview: Overview }) {
  return (
    <section aria-labelledby="games">
      <h2 id="games">Jeux associés</h2>
      {overview.games.length === 0 ? (
        <p>Aucun jeu pour l’instant. Choisis un fichier .exe ci-dessus.</p>
      ) : (
        <ul>
          {overview.games.map((game) => (
            <li key={game.id}>
              <div className="what">
                <strong>{game.name}</strong>
                <small title={game.path}>{game.path}</small>
              </div>
              <div className="amount">
                <strong>{formatDuration(game.totalMs)}</strong>
                <small>
                  {game.sessions} {game.sessions > 1 ? "sessions" : "session"}
                </small>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Sessions({ recent }: { recent: Overview["recent"] }) {
  return (
    <section aria-labelledby="sessions">
      <h2 id="sessions">Sessions récentes</h2>
      {recent.length === 0 ? (
        <p>Lance un jeu associé pour voir ta première session.</p>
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
