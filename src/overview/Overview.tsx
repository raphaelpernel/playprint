import {
  useEffect,
  useLayoutEffect,
  useState,
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from "react";
import { ActivateButton } from "../ActivateButton";
import { readStats, type Overview as Data, type Period, type Stats } from "../api";
import {
  count,
  dayRange,
  durationParts,
  formatDateTime,
  longDay,
  shortDuration,
} from "../format";
import { Icon } from "../icons";
import { statusDetail } from "../status";
import { Chart } from "./Chart";
import { PeriodPicker } from "./PeriodPicker";
import { Ranking } from "./Ranking";
import { widthInEms } from "./scale";

interface Props {
  overview: Data | undefined;
  /** Why the data cannot be read. */
  error: string | undefined;
  period: Period;
  onPeriod: (period: Period) => void;
  onGames: () => void;
  onAddGame: () => void;
  onOpen: (game: number) => void;
  /** Kept by the page, for the way back from a game. */
  figures: RefObject<Stats | undefined>;
}

export function Overview(props: Props) {
  const { overview, period, figures } = props;
  const [stats, setStats] = useState<Stats | undefined>(() => figures.current);
  const [failure, setFailure] = useState<string>();
  const [returned] = useState(() => figures.current !== undefined);

  // The kept figures may show a game that the new ones no longer have: a focus
  // that was on it stays in the page.
  useLayoutEffect(() => {
    if (returned && document.activeElement === document.body) {
      document.querySelector<HTMLElement>(".content")?.focus({ preventScroll: true });
    }
  }, [returned, stats]);

  // Rust says when something changed, through a new `overview`.
  useEffect(() => {
    if (!overview) return;
    let expected = true;
    readStats(period).then(
      (next) => {
        if (!expected) return;
        setStats(next);
        figures.current = next;
        setFailure(undefined);
      },
      (reason: unknown) => {
        if (expected) setFailure(String(reason));
      },
    );
    return () => {
      expected = false;
    };
  }, [overview, period, figures]);

  const error = props.error ?? failure;
  return (
    <div className="page overview">
      <div className="empreinte" aria-hidden="true" />
      {error ? <Unreadable reason={error} /> : overview && stats && (
        <Content {...props} overview={overview} stats={stats} />
      )}
    </div>
  );
}

function Hero({ tools, children }: { tools?: ReactNode; children: ReactNode }) {
  return (
    <div className="hero">
      <div className="hero-top">
        <h1>Aperçu</h1>
        {tools}
      </div>
      {children}
    </div>
  );
}

function Unreadable({ reason }: { reason: string }) {
  return (
    <Hero>
      <div className="message" role="alert">
        <h2>Tes données ne peuvent pas être lues</h2>
        <p>{reason}</p>
        <p>Rien n’est compté pour l’instant. Playprint n’a rien effacé.</p>
      </div>
    </Hero>
  );
}

function Content(props: Props & { overview: Data; stats: Stats }) {
  const { overview, stats } = props;
  const { status } = overview;
  const warning = status.kind === "error" && (
    <div className="warning" role="alert">
      <Icon name="alert" />
      <p>
        <strong>Le suivi a un problème.</strong> {status.message}
      </p>
    </div>
  );

  if (!stats.everPlayed) {
    return (
      <>
        <FirstVisit {...props} />
        {warning}
      </>
    );
  }
  return (
    <>
      <Hero
        tools={
          <PeriodPicker
            period={props.period}
            years={stats.years}
            onChange={props.onPeriod}
          />
        }
      >
        <p className="dates">
          <Icon name="calendar" />
          {dayRange(stats.from, stats.to)}
          {stats.trackingSince && (
            <span className="since">Suivi depuis le {longDay(stats.trackingSince)}</span>
          )}
        </p>
        <Total ms={stats.totalMs} />
        <p className="counts">
          <span>
            <Icon name="gamepad" size={22} />
            {count(stats.games, "jeu", "jeux")}
          </span>
          <span>
            <Icon name="sessions" size={22} />
            {count(stats.sessions, "session", "sessions")}
          </span>
        </p>
      </Hero>
      {warning}
      {stats.totalMs > 0 ? (
        <div className="columns">
          <section aria-labelledby="activity">
            <div className="section-top">
              <h2 id="activity">
                Activité par {stats.unit === "day" ? "jour" : "mois"}
              </h2>
              <p>{shortDuration(stats.averageMs)} / jour en moyenne</p>
            </div>
            {/* The bubble and the reachable bar start again with the period. */}
            <Chart key={stats.from + stats.to} stats={stats} />
          </section>
          <Ranking stats={stats} onAll={props.onGames} onOpen={props.onOpen} />
        </div>
      ) : (
        <EmptyPeriod overview={overview} onGames={props.onGames} />
      )}
    </>
  );
}

function Total({ ms }: { ms: number }) {
  const parts = durationParts(ms);
  const ems = { "--ems": widthInEms(parts) } as CSSProperties;
  return (
    <div className="total">
      <span style={ems}>
        {parts.map((part, index) =>
          index % 2 === 0 ? (
            part
          ) : (
            <small key={index} className={index === parts.length - 1 ? "last" : undefined}>
              {part}
            </small>
          ),
        )}
      </span>
    </div>
  );
}

function FirstVisit({ overview, onAddGame, onGames }: Props & { overview: Data }) {
  const known = overview.games.filter((game) => !game.ignored).length;
  if (overview.status.kind === "inactive") {
    return (
      <Hero>
        <div className="message">
          <h2>Le suivi n’est pas activé</h2>
          <p>{statusDetail(overview.status)}</p>
          <ActivateButton />
          <p>
            <button type="button" className="link" onClick={onGames}>
              {known > 0 ? "Voir les jeux trouvés" : "Voir l’écran Jeux"}
            </button>
          </p>
        </div>
      </Hero>
    );
  }
  return (
    <Hero>
      <div className="message">
        <h2>Lance un jeu pour voir ta première session</h2>
        <p>
          {known > 0
            ? `Playprint connaît déjà ${count(known, "jeu", "jeux")} sur ce PC. Le temps se compte dès que tu joues.`
            : "Playprint n’a encore trouvé aucun jeu sur ce PC. Ajoute le tien, il sera compté dès que tu joues."}
        </p>
        <button type="button" className="button primary" onClick={onAddGame}>
          <Icon name="plus" />
          Ajouter un jeu
        </button>
        {known > 0 && (
          <p>
            <button type="button" className="link" onClick={onGames}>
              Voir les jeux trouvés
            </button>
          </p>
        )}
      </div>
    </Hero>
  );
}

function EmptyPeriod(props: { overview: Data; onGames: () => void }) {
  const last = props.overview.recent.find((session) => session.counted);
  return (
    <section className="empty-period" aria-labelledby="empty">
      <h2 id="empty">Aucune partie sur cette période</h2>
      <p className="quiet">
        {last
          ? `Ta dernière session : ${last.game}, ${formatDateTime(last.startUtcMs)}.`
          : "Tes sessions plus anciennes sont toujours là."}{" "}
        Choisis une autre période pour revoir tes heures.
      </p>
      <p className="quiet">
        <button type="button" className="link" onClick={props.onGames}>
          Voir tous tes jeux
        </button>
      </p>
    </section>
  );
}
