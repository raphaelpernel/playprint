import {
  useEffect,
  useLayoutEffect,
  useRef,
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
  /** Opens the card of the period. */
  onShare: () => void;
  /** Kept by the page, for the way back from a game. */
  figures: RefObject<Figures | undefined>;
  /** Offers a backup when the data cannot be read. */
  recover: ReactNode;
  /** On the way back from a game: where Aperçu was left. */
  back: { scroll: number; focus: string } | undefined;
}

/** What "stats" answered, and what it was asked about. */
export interface Figures {
  stats: Stats;
  period: Period;
  overview: Data;
}

export function Overview(props: Props) {
  const { overview, period, figures } = props;
  // `fresh` once read since this screen opened; until then, kept from before.
  const [read, setRead] = useState<(Figures & { fresh: boolean }) | undefined>(
    () => figures.current && { ...figures.current, fresh: false },
  );
  const [failure, setFailure] = useState<string>();

  // Rust says when something changed, through a new `overview`.
  useEffect(() => {
    if (!overview) return;
    let expected = true;
    readStats(period).then(
      (stats) => {
        if (!expected) return;
        figures.current = { stats, period, overview };
        setRead({ stats, period, overview, fresh: true });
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
  // Kept figures are only drawn if nothing changed since they were read.
  const drawn =
    !error && read && (read.fresh || sameText(read.overview, overview)) ? read : undefined;
  // Those of another period keep their place, out of sight, until the new ones.
  const stale = drawn !== undefined && !sameText(drawn.period, period);
  useWayBack(props.back, drawn !== undefined, read?.fresh === true);

  return (
    <div className="page overview" data-stale={stale || undefined} aria-busy={stale}>
      <div className="empreinte" aria-hidden="true" />
      {error ? <Unreadable reason={error} recover={props.error && props.recover} /> : overview && drawn && (
        <Content {...props} overview={overview} stats={drawn.stats} />
      )}
    </div>
  );
}

const sameText = (one: unknown, other: unknown) =>
  JSON.stringify(one) === JSON.stringify(other);

/** Puts the page back where it was left, once there is something to put it on:
 *  the figures may have to be read again first. Never takes the focus from
 *  somewhere the player put it meanwhile. */
function useWayBack(back: Props["back"], drawn: boolean, fresh: boolean) {
  const [left] = useState(back);
  const pending = useRef(left);
  useLayoutEffect(() => {
    const content = document.querySelector<HTMLElement>(".content");
    const active = document.activeElement;
    if (!left || !content || (active !== document.body && active !== content)) {
      if (drawn && fresh) pending.current = undefined;
      return;
    }
    const wanted = pending.current;
    if (wanted && drawn) {
      content.scrollTo(0, wanted.scroll);
      // The game may have left the Top 3 meanwhile: the focus stays in the page.
      (document.getElementById(wanted.focus) ?? content).focus({ preventScroll: true });
      if (fresh) pending.current = undefined;
    } else if (active === document.body) {
      content.focus({ preventScroll: true });
    }
  }, [left, drawn, fresh]);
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

function Unreadable({ reason, recover }: { reason: string; recover: ReactNode }) {
  return (
    <Hero>
      <div className="message" role="alert">
        <h2>Tes données ne peuvent pas être lues</h2>
        <p>{reason}</p>
        <p>Rien n’est compté pour l’instant. Playprint n’a rien effacé.</p>
      </div>
      {recover}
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
          <div className="overview-tools">
            <PeriodPicker
              period={props.period}
              years={stats.years}
              onChange={props.onPeriod}
            />
            <ShareButton possible={stats.totalMs > 0} onShare={props.onShare} />
          </div>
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

/** Not `disabled` without any play: the keyboard could not reach the reason. */
function ShareButton({ possible, onShare }: { possible: boolean; onShare: () => void }) {
  return (
    <>
      <button
        type="button"
        id="share"
        className="button primary"
        aria-disabled={!possible}
        aria-describedby={possible ? undefined : "share-why"}
        onClick={() => possible && onShare()}
      >
        <Icon name="share" />
        Partager
      </button>
      {!possible && (
        <p id="share-why" className="share-why">
          Aucune partie à partager sur cette période
        </p>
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
