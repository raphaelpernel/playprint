import { useEffect, useRef, useState } from "react";
import { changeFile, chooseExe, setIgnored, type Game } from "./api";
import { ChooseFile } from "./ChooseFile";
import { formatDuration } from "./format";
import { gameLine, groupOf, type Group } from "./gameText";

export function Games({ games }: { games: Game[] }) {
  const [done, setDone] = useState("");
  const [failure, setFailure] = useState<{ game: number; message: string }>();
  const busy = useRef(false);
  /** Game whose row moves to another list, taking the focus with it. */
  const moving = useRef<{ game: number; from: Group }>(undefined);

  useEffect(() => {
    const target = moving.current;
    if (
      target &&
      games.some(
        (game) => game.id === target.game && groupOf(game) !== target.from,
      )
    ) {
      moving.current = undefined;
      document.getElementById(ignoreButtonId(target.game))?.focus();
    }
  }, [games]);

  /** One action at a time; it returns what to announce, if anything. */
  async function run(game: Game, action: () => Promise<string>) {
    if (busy.current) return;
    busy.current = true;
    setDone("");
    setFailure(undefined);
    moving.current = { game: game.id, from: groupOf(game) };
    try {
      const message = await action();
      // Nothing was done, so nothing moves.
      if (!message) moving.current = undefined;
      setDone(message);
    } catch (reason) {
      moving.current = undefined;
      setFailure({ game: game.id, message: String(reason) });
    } finally {
      busy.current = false;
    }
  }

  const change = (game: Game) =>
    run(game, async () => {
      const path = await chooseExe();
      if (!path) return "";
      await changeFile(game.id, path);
      return `Le fichier de ${game.name} est modifié. Ses heures sont conservées.`;
    });

  const ignore = (game: Game) =>
    run(game, async () => {
      await setIgnored(game.id, !game.ignored);
      return game.ignored
        ? `${game.name} est de nouveau suivi.`
        : `${game.name} est ignoré. Ses heures sont conservées.`;
    });

  const row = (game: Game) => {
    const group = groupOf(game);
    return (
      <li key={game.id}>
        <div className="what">
          <strong>{game.name}</strong>
          <small>{gameLine(game)}</small>
          <small title={game.path}>{game.path}</small>
        </div>
        <div className="amount">
          <strong>{formatDuration(game.totalMs)}</strong>
          <small>
            {game.sessions} {game.sessions > 1 ? "sessions" : "session"}
          </small>
        </div>
        {group === "confirm" && (
          <ChooseFile game={game} run={(action) => run(game, action)} />
        )}
        <div className="actions">
          {group === "followed" && (
            <button
              type="button"
              id={`change-${game.id}`}
              aria-label={`Modifier le fichier de ${game.name}`}
              onClick={() => void change(game)}
            >
              Modifier le fichier
            </button>
          )}
          <button
            type="button"
            id={ignoreButtonId(game.id)}
            aria-label={`${ignoreLabel(game)} ${game.name}`}
            onClick={() => void ignore(game)}
          >
            {ignoreLabel(game)}
          </button>
        </div>
        {failure?.game === game.id && (
          <p className="error" role="alert">
            {failure.message}
          </p>
        )}
      </li>
    );
  };

  const inGroup = (group: Group) =>
    games.filter((game) => groupOf(game) === group);
  const confirm = inGroup("confirm");
  const followed = inGroup("followed");
  const ignored = inGroup("ignored");

  return (
    <>
      {confirm.length > 0 && (
        <section aria-labelledby="confirm">
          <h2 id="confirm">Jeux à confirmer</h2>
          <ul>{confirm.map(row)}</ul>
        </section>
      )}
      <section aria-labelledby="games">
        <h2 id="games">Mes jeux</h2>
        <p className="done" role="status">
          {done}
        </p>
        {followed.length === 0 ? (
          <p>
            Aucun jeu suivi pour l’instant. Lance un jeu, puis utilise « Ajouter
            un jeu ouvert ».
          </p>
        ) : (
          <ul>{followed.map(row)}</ul>
        )}
      </section>
      {ignored.length > 0 && (
        <section aria-labelledby="ignored">
          <h2 id="ignored">Jeux ignorés</h2>
          <p>Leur temps n’est plus compté. Leurs heures passées sont conservées.</p>
          <ul>{ignored.map(row)}</ul>
        </section>
      )}
    </>
  );
}

const ignoreButtonId = (game: number) => `ignore-${game}`;
const ignoreLabel = (game: Game) => (game.ignored ? "Ne plus ignorer" : "Ignorer");
