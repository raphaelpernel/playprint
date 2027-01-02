import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  finishFirstLaunch,
  goToStep,
  keepGames,
  readSettings,
  readStartup,
  type GamesChoice,
  type Overview,
  type Step,
} from "../api";
import { Icon, type IconName } from "../icons";
import { Logo } from "../shell/Logo";
import { WindowBar } from "../shell/WindowBar";
import { SwitchSetting } from "../ui/Setting";
import { useTask } from "../ui/useTask";
import { FoundGames } from "./FoundGames";

const STEPS: [Step, string][] = [
  ["welcome", "Bienvenue"],
  ["games", "Mes jeux"],
  ["background", "En arrière-plan"],
];

/** Shown once, on a new installation. Rust keeps the step, so that closing or
 *  quitting comes back to it; what is ticked is only recorded with the step. */
export function FirstLaunch({ overview, step }: { overview: Overview; step: Step }) {
  /** Games the player unticked. Those left out earlier start unticked. */
  const [unticked, setUnticked] = useState<ReadonlySet<number>>(
    () => new Set(overview.games.filter((game) => game.ignored).map(({ id }) => id)),
  );
  const [pictures, setPictures] = useState(true);
  const [startup, setStartup] = useState<boolean>();
  const [updates, setUpdates] = useState(true);
  const task = useTask();
  const title = useRef<HTMLHeadingElement>(null);

  // What was already chosen, when the player comes back in the middle.
  useEffect(() => {
    readSettings().then(
      ({ coverDownload }) => setPictures(coverDownload),
      () => undefined,
    );
    readStartup().then(
      (state) => setStartup((chosen) => chosen ?? state === "on"),
      () => undefined,
    );
  }, []);

  useEffect(() => title.current?.focus({ preventScroll: true }), [step]);

  const choice = (kept: boolean): GamesChoice => {
    const ids = overview.games.map(({ id }) => id);
    return {
      kept: kept ? ids.filter((id) => !unticked.has(id)) : [],
      leftOut: ids.filter((id) => unticked.has(id)),
      pictures,
    };
  };

  const back = () =>
    void task.run(() => goToStep(step === "background" ? "games" : "welcome"));

  const next = () =>
    void task.run(() =>
      step === "welcome"
        ? goToStep("games")
        : step === "games"
          ? keepGames(choice(true))
          : finishFirstLaunch(true, startup ?? null, null, updates),
    );

  /** What was unticked or switched on this step is still followed. */
  const explore = () =>
    void task.run(() =>
      finishFirstLaunch(
        false,
        step === "background" ? (startup ?? null) : null,
        step === "games" ? choice(false) : null,
        step === "background" ? updates : null,
      ),
    );

  const place = STEPS.findIndex(([one]) => one === step);

  return (
    <div className="first" data-step={step}>
      <main className="content" key={step}>
        {step !== "games" && <div className="empreinte" aria-hidden="true" />}
        <div className="first-page">
          <div className="brand" data-tauri-drag-region="deep">
            <Logo />
            Playprint
          </div>
          {step === "welcome" && (
            <Welcome title={<h1 ref={title} id="title" tabIndex={-1}>Tes jeux, tes heures, sur ce PC.</h1>} />
          )}
          {step === "games" && (
            <FoundGames
              title={<h1 ref={title} id="title" tabIndex={-1}>Mes jeux</h1>}
              overview={overview}
              unticked={unticked}
              onUntick={setUnticked}
              pictures={pictures}
              onPictures={setPictures}
            />
          )}
          {step === "background" && (
            <Background
              title={<h1 ref={title} id="title" tabIndex={-1}>Playprint compte en arrière-plan</h1>}
              startup={startup ?? false}
              onStartup={setStartup}
              updates={updates}
              onUpdates={setUpdates}
            />
          )}
        </div>
      </main>
      <footer className="first-end">
        {task.error && (
          <p className="failure-text" role="alert">
            {task.error}
          </p>
        )}
        <div>
          <ol className="steps" aria-label="Étapes">
            {STEPS.map(([one, name], index) => (
              <li
                key={one}
                aria-current={one === step ? "step" : undefined}
                data-passed={index < place || undefined}
              >
                <span aria-hidden="true">
                  {index < place ? <Icon name="check" size={16} /> : index + 1}
                </span>
                {name}
              </li>
            ))}
          </ol>
          {step !== "welcome" && (
            <button type="button" id="first-back" className="button plain" onClick={back}>
              Retour
            </button>
          )}
          <button type="button" id="first-explore" className="button plain" onClick={explore}>
            Explorer sans activer
          </button>
          <button
            type="button"
            id="first-next"
            className="button primary"
            aria-disabled={task.busy}
            onClick={next}
          >
            {step === "background" ? "Activer le suivi" : "Continuer"}
          </button>
        </div>
      </footer>
      <WindowBar />
    </div>
  );
}

function Fact(props: { icon: IconName; title: string; children: ReactNode }) {
  return (
    <li>
      <Icon name={props.icon} size={24} />
      <h2>{props.title}</h2>
      <p>{props.children}</p>
    </li>
  );
}

function Welcome({ title }: { title: ReactNode }) {
  return (
    <>
      <div className="first-hero">
        {title}
        <p className="lead">
          Playprint compte le temps que tu passes sur tes jeux, qu’ils viennent de Steam,
          d’ailleurs ou d’un simple raccourci.
        </p>
        <p className="first-promise">
          Rien n’est regardé avant «&nbsp;Activer le suivi&nbsp;», à la dernière étape. Les heures
          déjà jouées ne peuvent pas être retrouvées.
        </p>
      </div>
      <ul className="facts">
        <Fact icon="radar" title="Ce qu’il regarde">
          Quelle application est au premier plan, toutes les 2 secondes.
        </Fact>
        <Fact icon="clock" title="Ce qu’il garde">
          Les sessions des jeux reconnus : quel jeu, quand et combien de temps. Sur ce PC,
          sans compte.
        </Fact>
        <Fact icon="eyeOff" title="Ce qu’il ne garde pas">
          Tes autres applications : aucune trace. Il n’enregistre ni l’écran, ni le
          clavier, ni la souris.
        </Fact>
      </ul>
    </>
  );
}

function Background(props: {
  title: ReactNode;
  startup: boolean;
  onStartup: (on: boolean) => void;
  updates: boolean;
  onUpdates: (on: boolean) => void;
}) {
  return (
    <>
      <div className="first-hero">
        {props.title}
        <p className="lead">Tu lances tes jeux comme d’habitude. Il fait le reste.</p>
        <div className="first-choice">
          <SwitchSetting
            id="startup"
            title="Ouvrir Playprint au démarrage de Windows"
            on={props.startup}
            onChange={props.onStartup}
          >
            Il s’ouvre masqué, près de l’horloge.
          </SwitchSetting>
          <SwitchSetting
            id="update-check"
            title="Vérifier les mises à jour"
            on={props.updates}
            onChange={props.onUpdates}
          >
            Au démarrage, puis une fois par jour, Playprint demande à GitHub si une
            nouvelle version existe, sans rien dire de toi ni de tes jeux. Rien ne
            s’installe sans ton clic.
          </SwitchSetting>
          <p className="small">Tu peux changer d’avis dans Réglages.</p>
        </div>
      </div>
      <ul className="facts">
        <Fact icon="close" title="La croix masque la fenêtre">
          Playprint reste ouvert et continue de compter. Son icône est près de l’horloge :
          un clic rouvre la fenêtre.
        </Fact>
        <Fact icon="power" title="«&nbsp;Quitter&nbsp;» arrête la mesure">
          Clic droit sur cette icône, puis «&nbsp;Quitter&nbsp;». Rien n’est compté tant que tu ne
          rouvres pas Playprint.
        </Fact>
        <Fact icon="pauseFilled" title="Une pause quand tu veux">
          Depuis la fenêtre ou l’icône. Elle dure jusqu’à «&nbsp;Reprendre&nbsp;», même après un
          redémarrage.
        </Fact>
      </ul>
    </>
  );
}
