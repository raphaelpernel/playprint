import { memo, useId } from "react";
import type { Game, Overview } from "../api";
import { Cover } from "../Cover";
import { clock, lastDay, shortDuration } from "../format";
import { gameLine } from "../gameText";
import { Icon } from "../icons";
import { openSession, useSessionTime } from "../timer";

export const cardId = (game: number) => `game-${game}`;

/** A game that was played. Its words are under the picture, never over it: they
 *  stay readable on any cover, and the printed title is not cut in two. */
export const GameCard = memo(function GameCard(props: {
  game: Game;
  today: string;
  /** Set for the game of the session in progress only. */
  live?: Overview;
  onOpen: (game: number) => void;
}) {
  const { game, live } = props;
  const id = useId();
  const playing = live?.status.kind === "inGame";
  return (
    <li>
      <button
        type="button"
        id={cardId(game.id)}
        className="card"
        data-playing={playing || undefined}
        aria-labelledby={`${id}-name`}
        aria-describedby={`${id}-more`}
        onClick={() => props.onOpen(game.id)}
      >
        <Cover game={game.id} title={game.name} />
        <span className="card-text">
          <span className="card-top" id={`${id}-more`}>
            <span className="cut">{gameLine(game)}</span>
            {live && (
              <span className="card-live">
                {playing ? (
                  <>
                    <Icon name="gamepadFilled" size={16} />
                    En jeu
                  </>
                ) : (
                  "Suspendu"
                )}
              </span>
            )}
          </span>
          <strong className="cut" id={`${id}-name`} title={game.name}>
            {game.name}
          </strong>
          <span className="card-bottom">
            <Icon name="clock" size={16} />
            <span className="sr-only">Temps total :</span>
            <b>{live ? <Total game={game} live={live} /> : shortDuration(game.totalMs)}</b>
            {live ? (
              <Timer live={live} />
            ) : (
              game.lastPlayedUtcMs !== null && (
                <span className="card-last">
                  <span className="sr-only">Dernière partie :</span>
                  {lastDay(game.lastPlayedUtcMs, props.today)}
                </span>
              )
            )}
          </span>
        </span>
      </button>
    </li>
  );
});

function Timer({ live }: { live: Overview }) {
  return <span className="card-timer">{clock(useSessionTime(live) ?? 0)}</span>;
}

/** The total and the timer beside it change at the same second. */
export function Total({ game, live }: { game: Game; live: Overview }) {
  return <>{shortDuration(useTotal(game, live))}</>;
}

export function useTotal(game: Game, live: Overview | undefined): number {
  const now = useSessionTime(live);
  const session = openSession(live);
  return session?.counted && now !== undefined
    ? game.totalMs + now - session.durationMs
    : game.totalMs;
}
