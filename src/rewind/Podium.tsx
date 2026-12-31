import { useEffect, useRef, type RefObject } from "react";
import { Cover } from "../Cover";
import { percentText, shortDuration } from "../format";
import { Icon } from "../icons";
import { TOP, type RankedGame, type ShareFigures } from "../share/figures";
import { othersText } from "../share/words";
import { choiceText, shareText, titleOf } from "./words";

/** The first games, then all the others on demand. Choosing one lights its months in
 *  the drawing; the mouse that moves over it shows them for a moment. */
export function Podium({
  figures,
  chosen,
  onChoose,
  onPoint,
  open,
  onOpen,
  more,
}: {
  figures: ShareFigures;
  /** Place in the ranking. */
  chosen: number | undefined;
  onChoose: (rank: number | undefined) => void;
  onPoint: (rank: number | undefined) => void;
  open: boolean;
  onOpen: (open: boolean) => void;
  more: RefObject<HTMLButtonElement | null>;
}) {
  const { others } = figures;
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    if (open) list.current?.scrollTo(0, 0);
  }, [open]);

  const choice = (rank: number) => ({
    type: "button" as const,
    "aria-pressed": chosen === rank,
    onClick: () => onChoose(chosen === rank ? undefined : rank),
    // Not on entering: a list that scrolls under a still mouse does that too.
    onPointerMove: () => onPoint(rank),
    onPointerLeave: () => onPoint(undefined),
  });

  return (
    <div className="rewind-words podium" data-open={open || undefined}>
      <h1 className="rise">{titleOf("podium", figures)}</h1>
      <ol className="podium-first rise">
        {figures.games.slice(0, TOP).map((game, rank) => (
          <li key={game.id}>
            <button {...choice(rank)} id={`rewind-game-${rank}`}>
              <span className="podium-colour" data-rank={rank} />
              <Cover game={game.id} title={game.name} />
              <span className="podium-name">
                <b title={game.name}>{game.name}</b>
                <span>{shareText(game, figures)}</span>
              </span>
              <span className="podium-hours">{shortDuration(game.durationMs)}</span>
            </button>
          </li>
        ))}
      </ol>
      {others && (
        <>
          <button
            type="button"
            id="rewind-others"
            className="podium-more rise"
            ref={more}
            aria-expanded={open}
            aria-controls="rewind-tail"
            onClick={() => onOpen(!open)}
          >
            <span className="podium-colour" data-rank="others" />
            {othersText(others.games)} · {shortDuration(others.durationMs)}
            <Icon name="down" size={18} />
          </button>
          <ul id="rewind-tail" className="podium-tail" aria-label="Les autres jeux" hidden={!open} ref={list}>
            {open &&
              figures.games.slice(TOP).map((game, index) => (
                <Row key={game.id} game={game} choice={choice(index + TOP)} />
              ))}
          </ul>
        </>
      )}
      {/* Open, the list takes its place on the screen: it is still read out. */}
      <p className="rewind-line podium-said" role="status">
        {choiceText(chosen, figures)}
      </p>
    </div>
  );
}

function Row({ game, choice }: { game: RankedGame; choice: React.ComponentProps<"button"> }) {
  return (
    <li>
      <button {...choice}>
        <span className="cut" title={game.name}>
          {game.name}
        </span>
        <span>{percentText(game.percent)}</span>
        <b>{shortDuration(game.durationMs)}</b>
      </button>
    </li>
  );
}
