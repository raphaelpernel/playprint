import { useEffect, useRef, useState } from "react";
import { changeFile, chooseExe, setIgnored, type Game } from "./api";
import { formatDuration } from "./format";

export function Games({ games }: { games: Game[] }) {
  const [done, setDone] = useState("");
  const [failure, setFailure] = useState<{ game: number; message: string }>();
  const busy = useRef(false);
  /** Game whose row moves to the other list, taking the focus with it. */
  const moving = useRef<{ game: number; ignored: boolean }>(undefined);

  useEffect(() => {
    const target = moving.current;
    if (
      target &&
      games.some(
        (game) => game.id === target.game && game.ignored === target.ignored,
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
    try {
      setDone(await action());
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
      const ignored = !game.ignored;
      moving.current = { game: game.id, ignored };
      await setIgnored(game.id, ignored);
      return ignored
        ? `${game.name} est ignoré. Ses heures sont conservées.`
        : `${game.name} est de nouveau suivi.`;
    });

  const row = (game: Game) => (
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
      <div className="actions">
        {!game.ignored && (
          <button
            type="button"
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

  const followed = games.filter((game) => !game.ignored);
  const ignored = games.filter((game) => game.ignored);

  return (
    <>
      <section aria-labelledby="games">
        <h2 id="games">Jeux associés</h2>
        <p className="done" role="status">
          {done}
        </p>
        {followed.length === 0 ? (
          <p>Aucun jeu suivi pour l’instant. Choisis un fichier .exe ci-dessus.</p>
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
