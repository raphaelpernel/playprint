import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  chooseImage,
  removeCover,
  setCover,
  setIgnored,
  setPaused,
  type Game,
  type Overview,
} from "../api";
import { ActivateButton } from "../ActivateButton";
import { Cover } from "../Cover";
import { useArt } from "../covers";
import { clock, count, hourText, shortDuration } from "../format";
import { isFollowedAgain, isPlayed, ORIGINS, originOf, question } from "../gameText";
import { ChooseFile } from "../games/ChooseFile";
import { useTotal } from "../games/GameCard";
import { Icon } from "../icons";
import { openSession, useSessionTime } from "../timer";
import { Menu, type Action } from "../ui/Menu";
import { Notice } from "../ui/Notice";
import { useTask } from "../ui/useTask";
import { ChangeFile, Rename } from "./Dialogs";
import { History } from "./History";

type Open = "rename" | "file" | "question";

export function GamePage(props: {
  game: Game;
  overview: Overview;
  /** The screen the back button returns to. */
  from: "Aperçu" | "Jeux";
  onBack: () => void;
}) {
  const { game, overview } = props;
  const art = useArt(game.id);
  const [open, setOpen] = useState<Open>();
  const [done, setDone] = useState("");
  const task = useTask();
  const session = openSession(overview);
  const live = session?.gameId === game.id ? overview : undefined;
  const asked = !game.ignored && (game.state === "confirm" || game.state === "shared");

  const act = (action: () => Promise<unknown>, message: string) => {
    setDone("");
    void task.run(action, () => setDone(message));
  };

  const ignore = () =>
    act(
      () => setIgnored(game.id, !game.ignored),
      game.ignored
        ? `${game.name} ${isFollowedAgain(game, overview) ? "est de nouveau suivi" : "n’est plus ignoré"}.`
        : `${game.name} est ignoré. Ses heures sont conservées.`,
    );

  const changePicture = async () => {
    const path = await chooseImage();
    if (path) act(() => setCover(game.id, path), "L’image est changée.");
  };

  const actions: Action[] = [
    { icon: "pencil", name: "Renommer", run: () => setOpen("rename") },
    {
      icon: "file",
      name: "Modifier le fichier",
      id: `change-${game.id}`,
      run: () => setOpen("file"),
    },
    { icon: "photo", name: "Changer l’image", run: () => void changePicture() },
    ...(art?.chosen
      ? [
          {
            icon: "undo",
            name: "Revenir à l’image automatique",
            run: () =>
              act(() => removeCover(game.id), "L’image automatique est de retour."),
          } satisfies Action,
        ]
      : []),
    {
      icon: game.ignored ? "eye" : "eyeOff",
      name: game.ignored ? "Ne plus ignorer" : "Ignorer ce jeu",
      id: `ignore-${game.id}`,
      run: ignore,
    },
  ];

  // The list of sessions fills the height that is left under what comes before.
  const list = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(560);
  const measure = () => {
    const head = list.current;
    const content = head?.closest(".content");
    if (!head || !content) return;
    // Its title and the names of its columns come before the first row.
    const start = head.getBoundingClientRect().top + content.scrollTop + 82;
    setTop(Math.round(start));
  };
  // After each drawing: a notice, a longer title or the session move the list.
  useLayoutEffect(measure);

  return (
    <div className="page game">
      <div className="art" data-live={live ? true : undefined} aria-hidden="true">
        {art?.wide ? (
          <Cover game={game.id} title={game.name} wide />
        ) : (
          <>
            <div className="waves" />
            <Cover game={game.id} title={game.name} />
          </>
        )}
        <div className="veil" />
      </div>
      <div className="game-top">
        <button type="button" id="back" className="back" onClick={props.onBack}>
          <Icon name="back" />
          {props.from}
        </button>
        <Menu label={`Actions pour ${game.name}`} actions={actions} />
      </div>
      <header className="game-head">
        <p className="origin">
          <Icon name="desktop" />
          {ORIGINS[originOf(game)]}
          {game.state === "uninstalled" && " · n’est plus installé"}
        </p>
        <h1 id="title" tabIndex={-1} title={game.name} data-size={titleSize(game.name)}>
          {game.name}
        </h1>
        <dl className="figures">
          <div>
            <dd>
              <TotalTime game={game} live={live} />
            </dd>
            <dt>Temps de jeu total</dt>
          </div>
          <div>
            <dd>{game.sessions}</dd>
            <dt>{game.sessions > 1 ? "Sessions" : "Session"}</dt>
          </div>
        </dl>
      </header>

      {live && <Band overview={live} />}
      <div className="game-notices">
        {overview.status.kind === "inactive" && (
          <Notice icon="radarOff" action={<ActivateButton />}>
            <strong>Le suivi n’est pas activé.</strong> Rien n’est compté pour l’instant.
          </Notice>
        )}
        {game.ignored && (
          <Notice
            icon="eyeOff"
            action={
              <button type="button" className="button" onClick={ignore}>
                Ne plus ignorer
              </button>
            }
          >
            <strong>Ce jeu est ignoré.</strong> Son temps n’est plus compté. Ses heures
            passées sont conservées.
          </Notice>
        )}
        {game.state === "launcher" && (
          <Notice
            tone="check"
            action={
              !game.ignored && (
                <button type="button" className="button" onClick={ignore}>
                  Ignorer ce jeu
                </button>
              )
            }
          >
            <strong>{game.launcher} est un launcher, pas un jeu.</strong> Son temps n’est
            plus compté. Les heures déjà comptées restent. Pour compter un jeu ici, choisis
            son programme avec « Modifier le fichier ».
          </Notice>
        )}
        {asked && (
          <Notice
            tone="check"
            action={
              <button
                type="button"
                className="button primary"
                onClick={() => setOpen("question")}
              >
                Choisir le fichier
              </button>
            }
          >
            <strong>Rien n’est compté pour ce jeu.</strong> {question(game)}
          </Notice>
        )}
        {game.state === "uninstalled" && !game.ignored && isPlayed(game) && (
          <Notice>
            <strong>Ce jeu n’est plus installé.</strong> Ses{" "}
            {count(game.sessions, "session", "sessions")} et ses heures restent ici. S’il
            revient, le suivi reprend tout seul.
          </Notice>
        )}
        {art?.damaged && (
          <Notice tone="check">
            <strong>Ton image ne peut plus être lue.</strong> Choisis-en une autre avec
            « Changer l’image ».
          </Notice>
        )}
        {task.error && <Notice tone="error">{task.error}</Notice>}
        <p className={done || task.busy ? "announce" : "sr-only"} role="status">
          {task.busy ? (
            "Un instant…"
          ) : (
            <>
              {done && <Icon name="check" />}
              {done}
            </>
          )}
        </p>
      </div>

      <div ref={list}>
        <History
          key={game.id}
          game={game.id}
          name={game.name}
          overview={overview}
          top={top}
          onDone={setDone}
        />
      </div>

      {open === "rename" && (
        <Rename game={game} onClose={() => setOpen(undefined)} onDone={setDone} />
      )}
      {open === "file" && (
        <ChangeFile game={game} onClose={() => setOpen(undefined)} onDone={setDone} />
      )}
      {open === "question" && (
        <ChooseFile game={game} active={overview.active} onClose={() => setOpen(undefined)} onDone={setDone} />
      )}
    </div>
  );
}

/** A long title takes smaller letters rather than the place of the figures. */
const titleSize = (name: string) =>
  name.length > 44 ? "small" : name.length > 18 ? "medium" : "large";

function TotalTime({ game, live }: { game: Game; live: Overview | undefined }) {
  return <>{shortDuration(useTotal(game, live))}</>;
}

/** The session in progress, with the only pause control of the window. */
function Band({ overview }: { overview: Overview }) {
  const [failure, setFailure] = useState("");
  const time = useSessionTime(overview) ?? 0;
  const session = openSession(overview);
  const playing = overview.status.kind === "inGame";
  const pausing = useRef(false);

  // Pausing ends the session, and this band with it: the focus goes to the same
  // control, which comes back beside the menu.
  useEffect(
    () => () => {
      if (!pausing.current) return;
      requestAnimationFrame(() => document.getElementById("pause")?.focus());
    },
    [],
  );

  const pause = () => {
    setFailure("");
    pausing.current = true;
    setPaused(true).catch((reason: unknown) => {
      pausing.current = false;
      setFailure(String(reason));
    });
  };

  return (
    <section className="band" aria-label="Session en cours" data-playing={playing}>
      <span className="band-icon">
        <Icon name={playing ? "gamepadFilled" : "clock"} size={22} />
      </span>
      <div>
        <strong>{playing ? "Session en cours" : "Session suspendue"}</strong>
        <p>
          {playing
            ? session && `Depuis ${hourText(session.startUtcMs)}`
            : "Elle continue si tu reviens dans les 2 minutes."}
        </p>
      </div>
      <p className="band-time">{clock(time)}</p>
      <button type="button" id="pause-game" className="button" onClick={pause}>
        <Icon name="pauseFilled" size={18} />
        Mettre en pause
      </button>
      {failure && (
        <p className="failure-text" role="alert">
          {failure}
        </p>
      )}
    </section>
  );
}
