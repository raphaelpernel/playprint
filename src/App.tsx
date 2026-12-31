import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  onOverviewChanged,
  readOverview,
  type Overview as Data,
  type Period,
  type Status,
} from "./api";
import { followCovers } from "./covers";
import { FirstLaunch } from "./first/FirstLaunch";
import { GamePage } from "./game/GamePage";
import { cardId } from "./games/GameCard";
import { Games } from "./games/Games";
import { FIRST_VIEW, type View } from "./games/list";
import { Overview, type Figures } from "./overview/Overview";
import { rankId } from "./overview/Ranking";
import { canRecover, UNFINISHED } from "./settings/dataText";
import { Rewind } from "./rewind/Rewind";
import { Recover } from "./settings/Recover";
import { Settings } from "./settings/Settings";
import { Unfinished } from "./settings/Unfinished";
import { Profile } from "./shell/Profile";
import { ShareScreen } from "./share/ShareScreen";
import { Sidebar, type Screen } from "./shell/Sidebar";
import { TrackingCard } from "./shell/TrackingCard";
import { WindowBar } from "./shell/WindowBar";
import { followSession, followTimer, openSession } from "./timer";
import { same } from "./ui/same";
import { useRefresh } from "./ui/useRefresh";
import { followUpdate, rereadUpdate } from "./update/updates";
import { UpdateStrip } from "./update/UpdateStrip";

/** Where the page goes once a backup replaced data that could not be read. */
const RECOVERED = "restore-data";

interface Visit {
  screen: Screen;
  /** The page of this game, inside Jeux. */
  game?: number;
  /** The card of this period, inside Aperçu or the Rewind. */
  share?: Period;
  /** The Rewind opens on the last view of this year, back from its card. */
  year?: number;
  /** Where the Rewind was opened from. */
  before?: Visit;
  /** Element that takes the focus on the new screen. */
  focus?: string;
  /** Where the screen was left. */
  scroll?: number;
  /** Set on what Aperçu opened, a game or the card: where Aperçu was left. */
  fromOverview?: number;
}

export function App() {
  const [overview, setOverview] = useState<Data>();
  const [error, setError] = useState<string>();
  const [visit, setVisit] = useState<Visit>({ screen: "overview" });
  const [period, setPeriod] = useState<Period>({ kind: "week" });
  const [view, setView] = useState<View>(FIRST_VIEW);
  const [adding, setAdding] = useState(false);
  /** The views of the Rewind are playing, over everything else. */
  const [rewinding, setRewinding] = useState(false);
  const content = useRef<HTMLElement>(null);
  /** Of Jeux, when a game page was opened. */
  const left = useRef(0);
  /** The last figures of Aperçu: coming back to it draws the page at once. */
  const figures = useRef<Figures>(undefined);
  const refresh = useRefresh();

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
    const listening = [onOverviewChanged(refresh), followTimer(), followCovers(), followUpdate()];
    return () => {
      for (const one of listening) void one.then((stop) => stop());
    };
  }, []);

  useLayoutEffect(() => {
    // Aperçu puts itself back: its figures may not be there yet.
    if (visit.screen === "overview" && !visit.share) return;
    if (visit.scroll !== undefined) content.current?.scrollTo(0, visit.scroll);
    if (visit.focus) {
      document.getElementById(visit.focus)?.focus({ preventScroll: true });
    }
  }, [visit]);

  const step = error ? undefined : overview?.firstLaunch;
  const first = useRef(false);
  useEffect(() => {
    // The first launch is over: the page that replaces it takes the focus.
    if (first.current && !step) content.current?.focus({ preventScroll: true });
    first.current = Boolean(step);
  }, [step]);

  // Kept with the data: read again once that can be read.
  const readable = !error;
  useEffect(() => void (readable && rereadUpdate()), [readable]);

  const status: Status | undefined = error
    ? { kind: "error", message: error }
    : overview?.status;
  const game = error
    ? undefined
    : overview?.games.find(({ id }) => id === visit.game);

  /** Other data, or none: what was chosen or kept for the old one goes. */
  const startOver = () => {
    figures.current = undefined;
    left.current = 0;
    setPeriod({ kind: "week" });
    setView(FIRST_VIEW);
  };
  const erased = () => {
    startOver();
    setVisit({ screen: "overview" });
  };

  const openGames = () => setVisit({ screen: "games", focus: "title" });
  const openGame = useCallback((id: number) => {
    left.current = content.current?.scrollTop ?? 0;
    setVisit({ screen: "games", game: id, focus: "back" });
  }, []);
  const openFromOverview = (id: number) =>
    setVisit({
      screen: "games",
      game: id,
      focus: "back",
      fromOverview: content.current?.scrollTop ?? 0,
    });
  const share = () =>
    setVisit({
      screen: "overview",
      share: period,
      focus: "back",
      fromOverview: content.current?.scrollTop ?? 0,
    });
  const leaveCard = () =>
    setVisit(
      visit.screen === "rewind"
        ? {
            screen: "rewind",
            ...(visit.share?.kind === "year" && { year: visit.share.year }),
            ...(visit.before && { before: visit.before }),
          }
        : { screen: "overview", scroll: visit.fromOverview ?? 0, focus: "share" },
    );
  const openRewind = () =>
    setVisit({
      screen: "rewind",
      before:
        visit.screen === "rewind"
          ? (visit.before ?? { screen: "overview" })
          : { ...visit, scroll: content.current?.scrollTop ?? 0 },
    });
  const shareYear = (year: number) =>
    setVisit({ ...visit, share: { kind: "year", year }, focus: "back" });
  const leaveRewind = () =>
    setVisit({ ...(visit.before ?? { screen: "overview" }), focus: "nav-rewind" });
  const back = () =>
    setVisit(
      visit.fromOverview !== undefined && visit.game !== undefined
        ? { screen: "overview", scroll: visit.fromOverview, focus: rankId(visit.game) }
        : {
            screen: "games",
            scroll: left.current,
            ...(visit.game !== undefined && { focus: cardId(visit.game) }),
          },
    );

  // Only the first answer says whether this is a first launch.
  if (!overview && !error) {
    return (
      <div className="first">
        <WindowBar />
      </div>
    );
  }
  if (error?.includes(UNFINISHED)) {
    return <Unfinished message={error} onErased={erased} />;
  }
  const recover = error && canRecover(error) && (
    <Recover
      onRecovered={() => {
        startOver();
        setVisit({ screen: "settings", focus: RECOVERED });
      }}
    />
  );
  if (overview && step) return <FirstLaunch overview={overview} step={step} />;
  const sharing = !error && overview && visit.share;
  return (
    <div className="shell">
      <Sidebar
        screen={visit.screen}
        onChange={(screen) =>
          screen === "rewind"
            ? openRewind()
            : setVisit(
                screen === "games" && visit.game !== undefined && visit.fromOverview === undefined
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
              visit.screen === "settings" ||
              (game !== undefined && openSession(overview)?.gameId === game.id)
            }
            onDetails={openGames}
          />
        )}
        <Profile
          name={(!error && overview?.nickname) || null}
          onOpen={() => setVisit({ screen: "settings", focus: "nickname" })}
        />
      </Sidebar>
      {/* A new element for each screen, so that it opens at its top. */}
      <main className="content" key={`${visit.screen}-${sharing ? "card" : game?.id}`} ref={content} tabIndex={-1}>
        {sharing ? (
          <ShareScreen
            overview={overview}
            period={sharing}
            from={visit.screen === "rewind" ? "Rewind" : "Aperçu"}
            onBack={leaveCard}
          />
        ) : visit.screen === "rewind" ? (
          <Rewind
            overview={overview}
            error={error}
            recover={recover}
            year={visit.year}
            onShare={shareYear}
            onGames={openGames}
            onClose={leaveRewind}
            onPlaying={setRewinding}
          />
        ) : visit.screen === "overview" ? (
          <Overview
            overview={overview}
            error={error}
            period={period}
            onPeriod={setPeriod}
            onGames={openGames}
            onOpen={openFromOverview}
            onShare={share}
            figures={figures}
            recover={recover}
            back={
              visit.focus ? { scroll: visit.scroll ?? 0, focus: visit.focus } : undefined
            }
            onAddGame={() => {
              openGames();
              setAdding(true);
            }}
          />
        ) : visit.screen === "settings" ? (
          <Settings
            overview={overview}
            error={error}
            target={visit.focus}
            recover={recover}
            onRestored={startOver}
            onErased={erased}
          />
        ) : game && overview ? (
          <GamePage
            game={game}
            overview={overview}
            from={visit.fromOverview === undefined ? "Jeux" : "Aperçu"}
            onBack={back}
          />
        ) : (
          <Games
            overview={overview}
            error={error}
            view={view}
            onView={setView}
            adding={adding}
            onAdding={setAdding}
            onOpen={openGame}
            refresh={refresh}
            recover={recover}
          />
        )}
      </main>
      {!error && overview && (
        <UpdateStrip
          playing={overview.running !== null || overview.status.kind === "inGame"}
          settings={visit.screen === "settings"}
          away={rewinding}
          onDetails={() => setVisit({ screen: "settings", focus: "part-updates" })}
        />
      )}
      <WindowBar />
    </div>
  );
}
