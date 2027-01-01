import { useRef, useState } from "react";
import type { CardChoice } from "../api";
import { count, shortDuration } from "../format";
import { plain } from "../games/list";
import { Icon } from "../icons";
import { LONGEST } from "../nickname";
import type { RankedGame } from "./figures";

/** From here on, a list is searched rather than read. */
const MANY = 8;

/** What the others will see. */
export function Choices(props: {
  /** All those of the period. */
  games: RankedGame[];
  /** Those of other periods too. */
  hidden: ReadonlySet<number>;
  onHidden: (hidden: ReadonlySet<number>) => void;
  choice: CardChoice;
  onChoice: (choice: CardChoice) => void;
  name: string;
  /** False when the name is refused. */
  onName: (name: string) => boolean;
}) {
  const { games, hidden, choice } = props;
  const [search, setSearch] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const wanted = plain(search).split(/\s+/).filter(Boolean);
  const found = games.filter(({ name }) => {
    const own = plain(name);
    return wanted.every((word) => own.includes(word));
  });

  const toggle = (game: number, shown: boolean) => {
    const next = new Set(hidden);
    if (shown) next.delete(game);
    else next.add(game);
    props.onHidden(next);
  };

  return (
    <>
      {games.length > 0 && (
        // Not a fieldset: its content would not shrink with it, nor scroll.
        <div className="share-games" role="group" aria-labelledby="share-games" ref={list}>
          <h2 id="share-games">Jeux sur la carte</h2>
          {games.length > MANY && (
            <div className="search">
              <Icon name="search" />
              <input
                type="search"
                id="share-search"
                aria-label="Chercher un jeu"
                placeholder="Chercher un jeu"
                autoComplete="off"
                spellCheck={false}
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
            </div>
          )}
          <div className="scroll">
            {found.map(({ id, name, durationMs }) => (
              <label key={id}>
                <input
                  type="checkbox"
                  id={`shown-${id}`}
                  checked={!hidden.has(id)}
                  onChange={(event) => toggle(id, event.target.checked)}
                />
                <span className="cut" title={name}>
                  {name}
                </span>
                <span className="share-hours">{shortDuration(durationMs)}</span>
              </label>
            ))}
            {found.length === 0 && <p className="small">Aucun jeu ne correspond.</p>}
          </div>
        </div>
      )}
      <p className="share-hidden small" role="status">
        {hidden.size > 0 && (
          <>
            <span>
              {count(hidden.size, "jeu masqué", "jeux masqués")} sur toutes tes cartes
            </span>
            <button
              type="button"
              id="show-all"
              className="link"
              onClick={() => {
                // This button goes away: the focus stays among the games.
                list.current?.querySelector("input")?.focus();
                props.onHidden(new Set());
              }}
            >
              Tout afficher
            </button>
          </>
        )}
      </p>
      <div className="share-choices">
        <label>
          <input
            type="checkbox"
            id="with-covers"
            checked={choice.covers}
            onChange={(event) => props.onChoice({ ...choice, covers: event.target.checked })}
          />
          Images des jeux
        </label>
        <div className="share-name">
          <label>
            <input
              type="checkbox"
              id="with-nickname"
              checked={choice.withNickname}
              onChange={(event) =>
                props.onChoice({ ...choice, withNickname: event.target.checked })
              }
            />
            Pseudo
          </label>
          {choice.withNickname && <Name name={props.name} onName={props.onName} />}
        </div>
      </div>
    </>
  );
}

/** What is too long stays in the field, with the reason: the card keeps the one
 *  before. */
function Name({ name, onName }: { name: string; onName: (name: string) => boolean }) {
  const [draft, setDraft] = useState<string>();
  const [refused, setRefused] = useState(false);
  const tell = (written: string) => setRefused(!onName(written));
  return (
    <>
      <div className="field">
        <input
          type="text"
          id="card-nickname"
          dir="auto"
          aria-label="Pseudo sur la carte"
          placeholder="Aucun"
          autoComplete="off"
          spellCheck={false}
          value={draft ?? name}
          aria-invalid={refused}
          aria-describedby={refused ? "card-nickname-error" : undefined}
          onChange={(event) => {
            setDraft(event.target.value);
            // A letter that an input method is still composing is not a name.
            if (!(event.nativeEvent as InputEvent).isComposing) tell(event.target.value);
          }}
          onCompositionEnd={(event) => tell(event.currentTarget.value)}
          onBlur={() => !refused && setDraft(undefined)}
        />
      </div>
      {refused && (
        <p id="card-nickname-error" className="failure-text small" role="alert">
          {LONGEST} caractères au maximum.
        </p>
      )}
    </>
  );
}
