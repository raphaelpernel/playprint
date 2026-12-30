import { useEffect, useState } from "react";
import {
  onOverviewChanged,
  readOverview,
  type Overview as Data,
  type Period,
  type Status,
} from "./api";
import { Library } from "./Library";
import { Overview } from "./overview/Overview";
import { Sidebar, type Screen } from "./shell/Sidebar";
import { TrackingCard } from "./shell/TrackingCard";
import { WindowBar } from "./shell/WindowBar";

export function App() {
  const [overview, setOverview] = useState<Data>();
  const [error, setError] = useState<string>();
  /** `focus` is the element that takes the focus on the new screen. */
  const [visit, setVisit] = useState<{ screen: Screen; focus?: string }>({
    screen: "overview",
  });
  const [period, setPeriod] = useState<Period>({ kind: "week" });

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

  useEffect(() => {
    if (visit.focus) document.getElementById(visit.focus)?.focus();
  }, [visit]);

  const status: Status | undefined = error
    ? { kind: "error", message: error }
    : overview?.status;
  const openGames = (focus: string) => setVisit({ screen: "games", focus });

  return (
    <div className="shell">
      <Sidebar screen={visit.screen} onChange={(screen) => setVisit({ screen })}>
        {status && (
          <TrackingCard
            status={status}
            overview={error ? undefined : overview}
            onDetails={() => openGames("title")}
          />
        )}
      </Sidebar>
      {/* A new element for each screen, so that it opens at its top. */}
      <main className="content" key={visit.screen}>
        {visit.screen === "games" ? (
          <Library overview={overview} status={status} readable={!error} />
        ) : (
          <Overview
            overview={overview}
            error={error}
            period={period}
            onPeriod={setPeriod}
            onGames={() => openGames("title")}
            onAddGame={() => openGames("add-open")}
          />
        )}
      </main>
      <WindowBar />
    </div>
  );
}
