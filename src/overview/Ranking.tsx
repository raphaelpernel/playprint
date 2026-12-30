import type { Stats } from "../api";
import { Cover } from "../Cover";
import { count, percentText, shortDuration } from "../format";
import { Icon } from "../icons";

export function Ranking(props: { stats: Stats; onAll: () => void }) {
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
          <li key={game.id} className="rank">
            <Cover game={game.id} title={game.name} wide>
              <span className="rank-number" aria-hidden="true">
                {String(index + 1).padStart(2, "0")}
              </span>
            </Cover>
            <div className="rank-text">
              <strong className="cut" title={game.name}>
                {game.name}
              </strong>
              <strong>{shortDuration(game.durationMs)}</strong>
              <span>{count(game.sessions, "session", "sessions")}</span>
              <span>{percentText(game.percent)}</span>
              <div className="progress" data-series={index} aria-hidden="true">
                <span style={{ width: `${game.percent}%` }} />
              </div>
            </div>
          </li>
        ))}
      </ol>
    </section>
  );
}
