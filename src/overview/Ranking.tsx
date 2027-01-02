import type { Stats } from "../api";
import { Cover } from "../Cover";
import { count, percentText, shortDuration } from "../format";
import { Icon } from "../icons";

export const rankId = (game: number) => `rank-${game}`;

export function Ranking(props: {
  stats: Stats;
  onAll: () => void;
  onOpen: (game: number) => void;
}) {
  const { top } = props.stats;
  return (
    <section aria-labelledby="ranking">
      <div className="section-top">
        <h2 id="ranking">
          {top.length > 2 ? "Top 3 des jeux" : top.length > 1 ? "Tes jeux" : "Ton jeu"}
        </h2>
        <button type="button" className="link" onClick={props.onAll}>
          Voir tout
          <span className="sr-only"> tes jeux</span>
          <Icon name="open" size={16} />
        </button>
      </div>
      <ol className="ranking">
        {top.map((game, index) => (
          <li key={game.id}>
            <button
              type="button"
              id={rankId(game.id)}
              className="rank"
              aria-labelledby={`${rankId(game.id)}-name`}
              aria-describedby={`${rankId(game.id)}-time ${rankId(game.id)}-sessions ${rankId(game.id)}-share`}
              onClick={() => props.onOpen(game.id)}
            >
              <Cover game={game.id} title={game.name} wide>
                <span className="rank-number" aria-hidden="true">
                  {String(index + 1).padStart(2, "0")}
                </span>
              </Cover>
              <span className="rank-text">
                <strong className="cut" id={`${rankId(game.id)}-name`} title={game.name}>
                  {game.name}
                </strong>
                <strong id={`${rankId(game.id)}-time`}>{shortDuration(game.durationMs)}</strong>
                <span id={`${rankId(game.id)}-sessions`}>
                  {count(game.sessions, "session", "sessions")}
                </span>
                <span id={`${rankId(game.id)}-share`}>{percentText(game.percent)}</span>
                <span className="progress" data-series={index} aria-hidden="true">
                  <span style={{ width: `${game.percent}%` }} />
                </span>
              </span>
            </button>
          </li>
        ))}
      </ol>
    </section>
  );
}
