import { memo, type ReactNode } from "react";
import type { Game } from "../api";
import { Cover } from "../Cover";
import { gameLine } from "../gameText";
import { cardId } from "./GameCard";

/** A game on one line: not played yet, to confirm or ignored. */
export const GameRow = memo(function GameRow(props: {
  game: Game;
  line?: string | undefined;
  onOpen: (game: number) => void;
  children?: ReactNode;
}) {
  const { game } = props;
  return (
    <li className="game-row">
      <button
        type="button"
        id={cardId(game.id)}
        className="game-open"
        onClick={() => props.onOpen(game.id)}
      >
        <Cover game={game.id} title={game.name} />
        <span className="game-words">
          <strong className="cut" title={game.name}>
            {game.name}
          </strong>
          <span className={props.line ? undefined : "cut"}>{props.line ?? gameLine(game)}</span>
        </span>
      </button>
      {props.children}
    </li>
  );
});
