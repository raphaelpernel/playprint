import { useState, type ReactNode } from "react";
import { refreshGames, type Game, type Overview } from "../api";
import { Cover } from "../Cover";
import { count } from "../format";
import { ORIGINS, originOf, sourceLine } from "../gameText";
import { AddGame } from "../games/AddGame";
import { byName } from "../games/list";
import { needsAttention } from "../games/Stores";
import { Icon } from "../icons";
import { SwitchSetting } from "../ui/Setting";

/** What the stores have on this PC. Everything is kept unless it is unticked. */
export function FoundGames(props: {
  title: ReactNode;
  overview: Overview;
  unticked: ReadonlySet<number>;
  onUntick: (unticked: ReadonlySet<number>) => void;
  pictures: boolean;
  onPictures: (pictures: boolean) => void;
}) {
  const { overview, unticked, onUntick } = props;
  const { detecting, sources } = overview;
  const [adding, setAdding] = useState(false);
  const [done, setDone] = useState("");
  const [failure, setFailure] = useState("");
  const games = [...overview.games].sort(byName);
  const kept = games.filter(({ id }) => !unticked.has(id)).length;
  const searching = detecting || sources.length === 0;

  const tick = (game: Game, ticked: boolean) => {
    const next = new Set(unticked);
    if (ticked) next.delete(game.id);
    else next.add(game.id);
    onUntick(next);
  };
  const search = () => {
    if (searching) return;
    setFailure("");
    setDone("");
    refreshGames().catch((reason: unknown) => setFailure(String(reason)));
  };

  return (
    <div className="found">
      <div className="found-words">
        {props.title}
        <p className="lead">
          {games.length > 0
            ? "Décoche ceux que tu veux laisser de côté. Un jeu gardé ne compte rien tant que tu n’y joues pas."
            : "Playprint cherche les jeux que Steam, Epic Games et Battle.net ont installés sur ce PC."}
        </p>
        <ul className="found-stores">
          {!searching &&
            sources.map((source) => (
              <li key={source.source} data-attention={needsAttention(source.state)}>
                {sourceLine(source)}
              </li>
            ))}
        </ul>
        <button
          type="button"
          id="first-search"
          className="link"
          aria-disabled={searching}
          onClick={search}
        >
          <Icon name="refresh" size={18} />
          Chercher à nouveau
        </button>
        <SwitchSetting
          id="pictures"
          title="Télécharger les images manquantes"
          on={props.pictures}
          onChange={props.onPictures}
        >
          Quand tu continues, Playprint demande à Steam l’image des jeux gardés qui n’en ont
          pas sur ce PC, avec leur numéro ou leur titre. Désactive-le ici, ou plus tard dans
          Réglages.
        </SwitchSetting>
      </div>

      <div className="found-list">
        <div className="found-top">
          <p role="status">
            {searching ? (
              "Recherche de tes jeux…"
            ) : games.length === 0 ? (
              "Aucun jeu trouvé"
            ) : (
              <>
                <strong>{count(kept, "jeu gardé", "jeux gardés")}</strong> sur {games.length}
              </>
            )}
          </p>
          {games.length > 1 && (
            <button
              type="button"
              id="first-all"
              className="link"
              onClick={() =>
                onUntick(kept > 0 ? new Set(games.map(({ id }) => id)) : new Set())
              }
            >
              {kept > 0 ? "Tout décocher" : "Tout garder"}
            </button>
          )}
          <button type="button" id="add" className="button" onClick={() => setAdding(true)}>
            <Icon name="plus" />
            Ajouter un jeu
          </button>
        </div>
        <p className={done ? "announce" : "sr-only"} role="status">
          {done && <Icon name="check" />}
          {done}
        </p>
        {failure && (
          <p className="failure-text" role="alert">
            {failure}
          </p>
        )}
        {games.length > 0 ? (
          <ul className="found-games">
            {games.map((game) => (
              <li key={game.id}>
                <label>
                  <input
                    type="checkbox"
                    checked={!unticked.has(game.id)}
                    onChange={(event) => tick(game, event.target.checked)}
                  />
                  <Cover game={game.id} title={game.name} />
                  <span className="game-words">
                    <strong className="cut" title={game.name}>
                      {game.name}
                    </strong>
                    <span className="cut">{lineOf(game)}</span>
                  </span>
                </label>
              </li>
            ))}
          </ul>
        ) : (
          !searching && (
            <p className="found-none">
              Ce n’est pas un problème. Ajoute un jeu maintenant avec sa fenêtre ouverte ou
              son fichier .exe, ou continue : tu pourras le faire plus tard dans Jeux.
            </p>
          )
        )}
      </div>
      {adding && (
        <AddGame
          games={overview.games}
          active={overview.active}
          onClose={() => setAdding(false)}
          onDone={setDone}
        />
      )}
    </div>
  );
}

function lineOf(game: Game): string {
  const origin = ORIGINS[originOf(game)];
  return game.state === "confirm" || game.state === "shared"
    ? `${origin} · fichier à préciser plus tard, dans Jeux`
    : origin;
}
