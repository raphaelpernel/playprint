import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  onOverviewChanged,
  readOverview,
  type Overview as Data,
  type Period,
  type Status,
} from "./api";
import { followCovers } from "./covers";
import { GamePage } from "./game/GamePage";
import { cardId } from "./games/GameCard";
import { Games } from "./games/Games";
import { FIRST_VIEW, type View } from "./games/list";
import { Overview } from "./overview/Overview";
import { Sidebar, type Screen } from "./shell/Sidebar";
import { TrackingCard } from "./shell/TrackingCard";
import { WindowBar } from "./shell/WindowBar";
import { followSession, followTimer, openSession } from "./timer";
import { same } from "./ui/same";

interface Visit {
  screen: Screen;
  /** The page of this game, inside Jeux. */
  game?: number;
  /** Element that takes the focus on the new screen. */
  focus?: string;
  /** Where the screen was left. */
  scroll?: number;
}

export function App() {
  const [overview, setOverview] = useState<Data>();
  const [error, setError] = useState<string>();
  const [visit, setVisit] = useState<Visit>({ screen: "overview" });
  const [period, setPeriod] = useState<Period>({ kind: "week" });
  const [view, setView] = useState<View>(FIRST_VIEW);
  const [adding, setAdding] = useState(false);
  const content = useRef<HTMLElement>(null);
  /** Of Jeux, when a game page was opened. */
  const left = useRef(0);

  useEffect(() => {
    const refresh = () => {
      readOverview().then(
        (next) => {
          followSession(next);
          setOverview((before) => {
            const known = new Map(before?.games.map((game) => [game.id, game]));
            return {
              ...next,
              games: next.games.map((game) => same(known.get(game.id), game)),
            };
          });
          setError(undefined);
        },
        (reason: unknown) => setError(String(reason)),
      );
    };
    refresh();
    const listening = [onOverviewChanged(refresh), followTimer(), followCovers()];
    return () => {
      for (const one of listening) void one.then((stop) => stop());
    };
  }, []);

  useLayoutEffect(() => {
    if (visit.scroll !== undefined) content.current?.scrollTo(0, visit.scroll);
    if (visit.focus) {
      document.getElementById(visit.focus)?.focus({ preventScroll: true });
    }
  }, [visit]);

  const status: Status | undefined = error
    ? { kind: "error", message: error }
    : overview?.status;
  const game = error
    ? undefined
    : overview?.games.find(({ id }) => id === visit.game);

  const openGames = () => setVisit({ screen: "games", focus: "title" });
  const openGame = useCallback((id: number) => {
    left.current = content.current?.scrollTop ?? 0;
    setVisit({ screen: "games", game: id, focus: "back" });
  }, []);
  const back = () =>
    setVisit({
      screen: "games",
      scroll: left.current,
      ...(visit.game !== undefined && { focus: cardId(visit.game) }),
    });

  return (
    <div className="shell">
      <Sidebar
        screen={visit.screen}
        onChange={(screen) =>
          setVisit(
            screen === "games" && visit.game !== undefined
              ? { screen, scroll: left.current }
              : { screen },
          )
        }
      >
        {status && (
          <TrackingCard
            status={status}
            overview={error ? undefined : overview}
            pausedElsewhere={
              game !== undefined && openSession(overview)?.gameId === game.id
            }
            onDetails={openGames}
          />
        )}
      </Sidebar>
      {/* A new element for each screen, so that it opens at its top. */}
      <main className="content" key={`${visit.screen}-${game?.id}`} ref={content}>
        {visit.screen === "overview" ? (
          <Overview
            overview={overview}
            error={error}
            period={period}
            onPeriod={setPeriod}
            onGames={openGames}
            onAddGame={() => {
              openGames();
              setAdding(true);
            }}
          />
        ) : game && overview ? (
          <GamePage game={game} overview={overview} onBack={back} />
        ) : (
          <Games
            overview={overview}
            error={error}
            view={view}
            onView={setView}
            adding={adding}
            onAdding={setAdding}
            onOpen={openGame}
          />
        )}
      </main>
      <WindowBar />
    </div>
  );
}
