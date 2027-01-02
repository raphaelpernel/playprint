import { useDeferredValue, useEffect, useRef, useState, type ReactNode } from "react";
import { setIgnored, type Game, type Overview } from "../api";
import { ActivateButton } from "../ActivateButton";
import { count, hourText } from "../format";
import { isFollowedAgain, question, sourceLine, type Origin } from "../gameText";
import { Icon } from "../icons";
import { statusDetail } from "../status";
import { openSession } from "../timer";
import { Notice } from "../ui/Notice";
import { Select } from "../ui/Select";
import type { Refresh } from "../ui/useRefresh";
import { AddGame } from "./AddGame";
import { ChooseFile } from "./ChooseFile";
import { GameCard } from "./GameCard";
import { GameRow } from "./GameRow";
import { arrange, FIRST_VIEW, isFiltered, type Order, type View } from "./list";
import { needsAttention, Stores } from "./Stores";

const ORDERS: [Order, string][] = [
  ["last", "Dernière partie"],
  ["time", "Temps de jeu"],
  ["name", "Nom"],
];
const FILTERS: [Origin | "all", string][] = [
  ["all", "Toutes les sources"],
  ["steam", "Steam"],
  ["epic", "Epic"],
  ["battlenet", "Battle.net"],
  ["manual", "Manuel"],
];
/** Before "Voir les autres": the played games stay in sight. */
const FIRST_QUESTIONS = 3;

export function Games(props: {
  overview: Overview | undefined;
  error: string | undefined;
  /** Offers a backup when the data cannot be read. */
  recover: ReactNode;
  view: View;
  onView: (view: View) => void;
  adding: boolean;
  onAdding: (adding: boolean) => void;
  onOpen: (game: number) => void;
  refresh: Refresh;
}) {
  const { overview, error } = props;
  const [stores, setStores] = useState(false);
  const [done, setDone] = useState("");
  const attention = overview?.sources.some(({ state }) => needsAttention(state));
  const known = overview?.games.filter(({ ignored }) => !ignored).length ?? 0;
  const readable = overview && !error;

  return (
    <div className="page games">
      <div className="waves" aria-hidden="true" />
      <div className="games-top">
        <h1 id="title" tabIndex={-1}>
          Jeux
        </h1>
        {readable && known > 0 && (
          <span className="tally">
            {known}
            <span className="sr-only"> {known > 1 ? "jeux" : "jeu"}</span>
          </span>
        )}
        {readable && (
          <div className="games-actions">
            <button
              type="button"
              id="stores"
              className="icon-button"
              aria-label={
                attention
                  ? "Jeux installés, un magasin demande ton attention"
                  : "Jeux installés"
              }
              title="Jeux installés"
              data-attention={attention || undefined}
              onClick={() => setStores(true)}
            >
              <Icon name="refresh" />
            </button>
            <button
              type="button"
              id="add"
              className="button primary"
              onClick={() => props.onAdding(true)}
            >
              <Icon name="plus" />
              Ajouter un jeu
            </button>
          </div>
        )}
      </div>
      {error && (
        <Notice tone="error">
          <strong>Tes données ne peuvent pas être lues.</strong> {error} Rien n’est
          compté pour l’instant. Playprint n’a rien effacé.
        </Notice>
      )}
      {error && props.recover}
      {readable && (
        <Content {...props} overview={overview} done={done} onDone={setDone} />
      )}
      {stores && overview && (
        <Stores
          overview={overview}
          onClose={() => setStores(false)}
          onRefresh={() => {
            setDone("");
            props.refresh.start();
          }}
        />
      )}
      {props.adding && readable && (
        <AddGame
          games={overview.games}
          active={overview.active}
          onClose={() => props.onAdding(false)}
          onDone={setDone}
        />
      )}
    </div>
  );
}

function Content(props: {
  overview: Overview;
  view: View;
  onView: (view: View) => void;
  onAdding: (adding: boolean) => void;
  onOpen: (game: number) => void;
  refresh: Refresh;
  done: string;
  onDone: (message: string) => void;
}) {
  const { overview, view, onView, onOpen, onDone, refresh } = props;
  const { status, games, today } = overview;
  const [asking, setAsking] = useState<number>();
  const [failure, setFailure] = useState("");
  const change = (part: Partial<View>) => onView({ ...view, ...part });

  // Typing stays quick with hundreds of games: the list follows a little later.
  const wanted = useDeferredValue(view);
  const session = openSession(overview);
  const { confirm, played, unplayed, ignored } = arrange(games, wanted, session?.gameId);
  const filtered = isFiltered(wanted);
  const nothing = confirm.length + played.length + unplayed.length === 0;
  const unfolded = view.ignored || (filtered && nothing);
  const questions =
    view.confirm || confirm.length <= FIRST_QUESTIONS + 1
      ? confirm
      : confirm.slice(0, FIRST_QUESTIONS);

  /** The row that held the focus goes to another part of the page. */
  const moving = useRef(false);
  useEffect(() => {
    if (!moving.current) return;
    moving.current = false;
    if (document.activeElement === document.body) {
      document.getElementById("title")?.focus({ preventScroll: true });
    }
  }, [games]);

  const ignore = async (game: Game) => {
    setFailure("");
    moving.current = true;
    try {
      await setIgnored(game.id, !game.ignored);
      onDone(
        game.ignored
          ? `${game.name} ${isFollowedAgain(game, overview) ? "est de nouveau suivi" : "n’est plus ignoré"}.`
          : `${game.name} est ignoré. Ses heures sont conservées.`,
      );
    } catch (reason) {
      moving.current = false;
      setFailure(String(reason));
    }
  };

  const asked = games.find(({ id }) => id === asking);

  // What the window "Jeux installés" showed, now that it closes on "Actualiser".
  const searching = refresh.asked && overview.detecting;
  const troubled =
    refresh.asked && !overview.detecting
      ? overview.sources.filter(({ state }) => needsAttention(state))
      : [];

  return (
    <>
      {status.kind === "inactive" && (
        <Notice icon="radarOff" action={<ActivateButton />}>
          <strong>Le suivi n’est pas activé.</strong> Tu peux préparer ta liste. Rien n’est
          compté pour l’instant.
        </Notice>
      )}
      {status.kind === "error" && (
        <Notice tone="error">
          <strong>Le suivi a un problème.</strong> {status.message}
        </Notice>
      )}
      {status.kind === "unidentified" ? (
        <Notice tone="check">
          <strong>Jeu non identifiable.</strong> {statusDetail(status)}
        </Notice>
      ) : (
        overview.deniedUtcMs !== null && (
          <Notice tone="check">
            <strong>Jeu non identifiable.</strong> À {hourText(overview.deniedUtcMs)},
            Windows a refusé d’indiquer quel programme était au premier plan. Si
            c’était un jeu, ce temps n’est pas compté : ouvre sa fiche et vérifie son
            fichier avec « Modifier le fichier ». Un jeu protégé peut rester
            incompatible.
          </Notice>
        )
      )}
      <p className={props.done || searching ? "announce" : "sr-only"} role="status">
        {searching ? (
          "Recherche des jeux installés…"
        ) : (
          <>
            {props.done && <Icon name="check" />}
            {props.done}
          </>
        )}
      </p>
      {refresh.error && <Notice tone="error">{refresh.error}</Notice>}
      {troubled.length > 0 && (
        <Notice tone="check">
          {troubled.map((source) => (
            <p key={source.source}>{sourceLine(source)}</p>
          ))}
        </Notice>
      )}
      {failure && <Notice tone="error">{failure}</Notice>}

      {games.length === 0 ? (
        <div className="nothing">
          <h2>Aucun jeu pour l’instant</h2>
          <p>
            Playprint n’a rien trouvé dans Steam, Epic Games et Battle.net sur ce PC.
            Lance ton jeu, puis utilise « Ajouter un jeu ».
          </p>
        </div>
      ) : (
        <>
          <search className="tools">
            <label className="search">
              <Icon name="search" />
              <input
                id="search"
                type="search"
                placeholder="Rechercher un jeu"
                aria-label="Rechercher un jeu"
                autoComplete="off"
                spellCheck={false}
                value={view.search}
                onChange={(event) => change({ search: event.target.value })}
              />
            </label>
            <Select
              id="order"
              label="Trier par"
              icon="sort"
              value={view.order}
              options={ORDERS}
              onChange={(order) => change({ order })}
            />
            <Select
              id="origin"
              label="Source"
              icon="filter"
              value={view.origin}
              options={FILTERS}
              onChange={(origin) => change({ origin })}
            />
          </search>

          <p className="sr-only" role="status">
            {filtered &&
              count(
                confirm.length + played.length + unplayed.length + ignored.length,
                "jeu correspond",
                "jeux correspondent",
              )}
          </p>

          {filtered && nothing && (
            <div className="nothing">
              <h2>
                {ignored.length > 0
                  ? "Seulement parmi les jeux ignorés"
                  : "Aucun jeu ne correspond"}
              </h2>
              <p>
                {wanted.search.trim()
                  ? `Rien pour « ${wanted.search.trim()} »`
                  : "Rien"}
                {wanted.origin !== "all" &&
                  ` dans ${FILTERS.find(([value]) => value === wanted.origin)?.[1]}`}
                .
              </p>
              <button
                type="button"
                className="button"
                onClick={() => {
                  change({ search: FIRST_VIEW.search, origin: FIRST_VIEW.origin });
                  document.getElementById("search")?.focus();
                }}
              >
                Effacer la recherche et le filtre
              </button>
            </div>
          )}

          {confirm.length > 0 && (
            <section className="questions" aria-labelledby="confirm">
              <h2 id="confirm">
                {confirm.length > 1 ? `${confirm.length} jeux` : "Un jeu"} à confirmer
              </h2>
              <p className="quiet-text">
                Playprint n’est pas sûr du programme à compter. Choisis le fichier du jeu :
                la réponse est retenue.
              </p>
              <ul>
                {questions.map((game) => (
                  <GameRow key={game.id} game={game} line={game.state === "shared" ? question(game) : undefined} onOpen={onOpen}>
                    <button
                      type="button"
                      className="button"
                      aria-label={`Choisir le fichier de ${game.name}`}
                      onClick={() => setAsking(game.id)}
                    >
                      Choisir le fichier
                    </button>
                    <IgnoreButton game={game} onIgnore={ignore} />
                  </GameRow>
                ))}
              </ul>
              {questions.length < confirm.length && (
                <button
                  type="button"
                  className="link"
                  onClick={() => change({ confirm: true })}
                >
                  Voir les {confirm.length - questions.length} autres
                </button>
              )}
            </section>
          )}

          {played.length > 0 && (
            <section aria-labelledby="played">
              <h2 id="played" className={confirm.length > 0 ? undefined : "sr-only"}>
                Déjà joués
              </h2>
              <ul className="cards">
                {played.map((game) => (
                  <GameCard
                    key={game.id}
                    game={game}
                    today={today}
                    live={game.id === session?.gameId ? overview : undefined}
                    onOpen={onOpen}
                  />
                ))}
              </ul>
            </section>
          )}

          {unplayed.length > 0 && (
            <section aria-labelledby="unplayed">
              <h2 id="unplayed">Pas encore joués</h2>
              <p className="quiet-text">
                Rien n’est compté pour eux tant que tu n’y joues pas.
              </p>
              <ul className="rows">
                {unplayed.map((game) => (
                  <GameRow key={game.id} game={game} onOpen={onOpen} />
                ))}
              </ul>
            </section>
          )}

          {ignored.length > 0 && (
            <section aria-labelledby="ignored">
              <h2 id="ignored">
                <button
                  type="button"
                  className="fold"
                  id="ignored-fold"
                  aria-expanded={unfolded}
                  onClick={() => change({ ignored: !unfolded })}
                >
                  <Icon name="right" size={18} />
                  Jeux ignorés
                  <span className="tally">{ignored.length}</span>
                </button>
              </h2>
              {unfolded && (
                <>
                  <p className="quiet-text">
                    Leur temps n’est plus compté. Leurs heures passées sont conservées.
                  </p>
                  <ul className="rows">
                    {ignored.map((game) => (
                      <GameRow key={game.id} game={game} onOpen={onOpen}>
                        <IgnoreButton game={game} onIgnore={ignore} />
                      </GameRow>
                    ))}
                  </ul>
                </>
              )}
            </section>
          )}
        </>
      )}
      {asked && (
        <ChooseFile
          game={asked}
          active={overview.active}
          onClose={() => {
            moving.current = true;
            setAsking(undefined);
          }}
          onDone={onDone}
        />
      )}
    </>
  );
}

function IgnoreButton(props: { game: Game; onIgnore: (game: Game) => Promise<void> }) {
  const { game } = props;
  const label = game.ignored ? "Ne plus ignorer" : "Ignorer";
  return (
    <button
      type="button"
      id={`ignore-${game.id}`}
      className={game.ignored ? "button" : "button plain"}
      aria-label={`${label} ${game.name}`}
      onClick={() => void props.onIgnore(game)}
    >
      {label}
    </button>
  );
}
