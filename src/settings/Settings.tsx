import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import {
  readSettings,
  readStartup,
  setCoverDownload,
  setIgnored,
  setPaused,
  setStartup,
  setTheme,
  type Game,
  type Overview,
  type Settings as Choices,
  type StartupState,
  type Theme,
} from "../api";
import { ActivateButton } from "../ActivateButton";
import { shortDuration } from "../format";
import { gameLine, isFollowedAgain, isPlayed } from "../gameText";
import { Icon } from "../icons";
import { cardText } from "../shell/trackingText";
import { statusDetail } from "../status";
import { Notice } from "../ui/Notice";
import { Setting, SwitchSetting } from "../ui/Setting";
import { useChoice } from "../ui/useChoice";
import { useUpdate } from "../update/updates";
import { Data } from "./Data";
import { DeleteCovers, Licences } from "./Dialogs";
import { STAYS, whatLeaves } from "./leaves";
import { Nickname } from "./Nickname";
import { Part } from "./Part";
import { Updates } from "./Updates";

const THEMES: [Theme, string][] = [
  ["system", "Système"],
  ["light", "Clair"],
  ["dark", "Sombre"],
];
/** Before "Voir les autres". */
const FIRST_IGNORED = 5;

export function Settings(props: {
  overview: Overview | undefined;
  error: string | undefined;
  /** What it was opened for: this element takes the focus. */
  target: string | undefined;
  /** Offers that, beside the error. */
  recover: ReactNode;
  /** All the data was replaced by that of a backup. */
  onRestored: () => void;
  onErased: () => void;
}) {
  const { overview, error } = props;
  const [choices, setChoices] = useState<Choices>();
  const [failure, setFailure] = useState("");

  const read = useCallback(
    () =>
      readSettings().then(
        (next) => {
          setChoices(next);
          setFailure("");
        },
        (reason: unknown) => setFailure(String(reason)),
      ),
    [],
  );
  useEffect(() => void read(), [read]);

  // The field only exists once the choices are read.
  const ready = choices !== undefined && overview !== undefined && !error;
  const { target } = props;
  useEffect(() => {
    if (ready && target) document.getElementById(target)?.focus();
  }, [ready, target]);

  const unreadable = error ?? failure;
  return (
    <div className="page settings">
      <div className="waves" aria-hidden="true" />
      <h1 id="title" tabIndex={-1}>
        Réglages
      </h1>
      {unreadable && (
        <Notice tone="error">
          <strong>Tes réglages ne peuvent pas être lus.</strong> {unreadable} Playprint
          n’a rien effacé.
        </Notice>
      )}
      {error && props.recover}
      {overview && choices && !error && (
        <Content
          overview={overview}
          choices={choices}
          read={read}
          recovered={target === "restore-data"}
          onRestored={props.onRestored}
          onErased={props.onErased}
        />
      )}
    </div>
  );
}

function Content(props: {
  overview: Overview;
  choices: Choices;
  read: () => Promise<void>;
  recovered: boolean;
  onRestored: () => void;
  onErased: () => void;
}) {
  const { overview, choices, read } = props;
  const [open, setOpen] = useState<"delete" | "licences">();
  const [deleted, setDeleted] = useState(false);
  const theme = useChoice(choices.theme, setTheme, read);
  const download = useChoice(choices.coverDownload, setCoverDownload, read);
  const update = useUpdate();
  const updates = (update?.automatic ?? false) && !update?.waiting;

  return (
    <>
      <Part id="part-profile" title="Profil">
        <Nickname name={overview.nickname} />
      </Part>

      <Part id="part-tracking" title="Suivi">
        <Tracking overview={overview} />
        <OpenWithWindows />
      </Part>

      <Part id="part-look" title="Apparence">
        <Setting
          title={<span id="theme-title">Thème</span>}
          error={theme.error}
          control={
            <div className="picker" role="radiogroup" aria-labelledby="theme-title">
              {THEMES.map(([value, name]) => (
                <label key={value} data-label={name}>
                  <input
                    type="radio"
                    name="theme"
                    className="sr-only"
                    value={value}
                    checked={theme.value === value}
                    onChange={() => theme.choose(value)}
                  />
                  {name}
                </label>
              ))}
            </div>
          }
        >
          <p className="setting-about">«&nbsp;Système&nbsp;» suit le mode de Windows.</p>
        </Setting>
      </Part>

      <Part id="part-pictures" title="Images des jeux">
        <SwitchSetting
          id="download"
          title="Télécharger les images manquantes"
          on={download.value ?? false}
          error={download.error}
          onChange={download.choose}
        >
          Playprint prend d’abord les images déjà sur ce PC. Désactivé, il ne demande plus
          rien à Steam, et les images déjà gardées restent.
        </SwitchSetting>
        <Setting
          title="Images gardées"
          control={
            <button
              type="button"
              id="delete-covers"
              className="button"
              onClick={() => {
                setDeleted(false);
                setOpen("delete");
              }}
            >
              Supprimer les images gardées
            </button>
          }
        >
          <p className="setting-about">Celles que tu as choisies toi-même partent aussi.</p>
          <p className="saved" role="status">
            {deleted && "Les images gardées sont supprimées."}
          </p>
        </Setting>
      </Part>

      <Ignored games={overview.games} active={overview.active} />

      <Data
        overview={overview}
        recovered={props.recovered}
        onRestored={() => {
          props.onRestored();
          void read();
        }}
        onErased={props.onErased}
      />

      <Updates version={choices.version} />

      <Part id="part-privacy" title="Confidentialité">
        <div className="setting-text">
          <p>{STAYS}</p>
          {whatLeaves(download.value ?? true, updates).map((said) => (
            <p key={said}>{said}</p>
          ))}
        </div>
      </Part>

      <Part id="part-about" title="À propos">
        <Setting
          title={`Playprint ${choices.version}`}
          control={
            <button
              type="button"
              id="licences"
              className="button"
              onClick={() => setOpen("licences")}
            >
              Voir les licences
            </button>
          }
        >
          <p className="setting-about">Polices Inter et Space Grotesk, icônes Appica.</p>
        </Setting>
      </Part>

      {open === "delete" && (
        <DeleteCovers
          download={download.value ?? true}
          onClose={() => setOpen(undefined)}
          onDone={() => setDeleted(true)}
        />
      )}
      {open === "licences" && <Licences onClose={() => setOpen(undefined)} />}
    </>
  );
}

function Tracking({ overview }: { overview: Overview }) {
  const [failure, setFailure] = useState("");
  const { status, active, paused } = overview;
  const text = cardText(status);

  const toggle = () => {
    setFailure("");
    setPaused(!paused).catch((reason: unknown) => setFailure(String(reason)));
  };

  return (
    <Setting
      title={
        <span className="tracking-now" data-state={text.state}>
          <Icon name={text.icon} size={18} />
          {status.kind === "inactive" ? "Suivi non activé" : text.badge}
          {status.kind === "inGame" && ` · ${status.game}`}
        </span>
      }
      error={failure}
      control={
        active ? (
          <button type="button" id="pause" className="button" onClick={toggle}>
            <Icon name={paused ? "playFilled" : "pauseFilled"} size={18} />
            {paused ? "Reprendre" : "Mettre en pause"}
          </button>
        ) : (
          <ActivateButton onError={setFailure} />
        )
      }
    >
      <p className="setting-about">{statusDetail(status)}</p>
    </Setting>
  );
}

/** What Windows really does. It is read again when the player comes back to the
 *  window, perhaps from Windows' own settings. */
function OpenWithWindows() {
  const [state, setState] = useState<StartupState>();
  const [unread, setUnread] = useState("");

  const read = useCallback(
    () =>
      readStartup().then(
        (next) => {
          setState(next);
          setUnread("");
        },
        (reason: unknown) => {
          setState(undefined);
          setUnread(String(reason));
        },
      ),
    [],
  );
  useEffect(() => {
    void read();
    const again = () => void read();
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [read]);

  const choice = useChoice(state && state === "on", setStartup, read);
  return (
    <SwitchSetting
      id="startup"
      title="Ouvrir Playprint au démarrage de Windows"
      on={choice.value ?? false}
      error={choice.error || unread}
      onChange={choice.choose}
    >
      Il s’ouvre masqué, près de l’horloge. Si le suivi est en pause, il le reste.
      {state === "blocked" && !choice.error && (
        <span className="setting-check">
          Désactivé dans Windows. Pour l’autoriser : Paramètres de Windows, Applications,
          Démarrage.
        </span>
      )}
    </SwitchSetting>
  );
}

function Ignored({ games, active }: { games: Game[]; active: boolean }) {
  const [all, setAll] = useState(false);
  const [done, setDone] = useState("");
  const [failure, setFailure] = useState<{ game: number; reason: string }>();
  const ignored = games.filter((game) => game.ignored);
  const shown = all ? ignored : ignored.slice(0, FIRST_IGNORED);

  /** The row that held the focus is gone. */
  const moving = useRef(false);
  useEffect(() => {
    if (!moving.current) return;
    moving.current = false;
    if (document.activeElement === document.body) {
      document.getElementById("part-ignored")?.focus({ preventScroll: true });
    }
  }, [games]);

  const follow = (game: Game) => {
    setFailure(undefined);
    setDone("");
    moving.current = true;
    setIgnored(game.id, false).then(
      () => {
        const again = isFollowedAgain(game, { active });
        setDone(`${game.name} ${again ? "est de nouveau suivi" : "n’est plus ignoré"}.`);
      },
      (reason: unknown) => {
        moving.current = false;
        setFailure({ game: game.id, reason: String(reason) });
      },
    );
  };

  return (
    <Part id="part-ignored" title="Jeux ignorés">
      <p className={done ? "announce" : "sr-only"} role="status">
        {done && <Icon name="check" />}
        {done}
      </p>
      {ignored.length === 0 ? (
        <p className="setting-text">
          Aucun jeu ignoré. Pour en laisser un de côté, ouvre sa fiche dans Jeux.
        </p>
      ) : (
        <ul>
          {shown.map((game) => (
            <li key={game.id}>
              <Setting
                title={<span className="cut" title={game.name}>{game.name}</span>}
                error={failure?.game === game.id ? failure.reason : ""}
                control={
                  <button
                    type="button"
                    className="button"
                    aria-label={`Ne plus ignorer ${game.name}`}
                    onClick={() => follow(game)}
                  >
                    Ne plus ignorer
                  </button>
                }
              >
                <p className="setting-about">
                  {gameLine(game)}
                  {isPlayed(game) && ` · ${shortDuration(game.totalMs)} conservées`}
                </p>
              </Setting>
            </li>
          ))}
        </ul>
      )}
      {shown.length < ignored.length && (
        <button type="button" className="link more" onClick={() => setAll(true)}>
          Voir les {ignored.length - shown.length} autres
        </button>
      )}
    </Part>
  );
}
