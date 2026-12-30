import { useState, type KeyboardEvent } from "react";
import type { Stats } from "../api";
import { barLabel, barName, exactDuration, shortDuration } from "../format";
import { axis, axisLabel } from "./scale";

const MANY = 12;

/** The names behind the parts of a bar, in the same order. */
const seriesOf = (stats: Stats) => [
  ...stats.top.map((game) => game.name),
  ...(stats.others ? ["Autres"] : []),
];
/** "Autres" keeps its grey even when fewer than three games come before it. */
const colour = (stats: Stats, index: number) =>
  index < stats.top.length ? index : 3;

export function Chart({ stats }: { stats: Stats }) {
  const { bars, unit } = stats;
  const [hovered, setHovered] = useState<number>();
  const [focused, setFocused] = useState<number>();
  /** The one bar the Tab key reaches; the arrows move it. */
  const [entry, setEntry] = useState(0);
  const names = seriesOf(stats);
  const lines = axis(Math.max(...bars.map((bar) => bar.totalMs)));
  const top = lines.at(-1) || 1;
  const reachable = Math.min(entry, bars.length - 1);
  const shown = hovered ?? focused;

  const move = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      setHovered(undefined);
      setFocused(undefined);
      return;
    }
    const target = {
      ArrowLeft: reachable - 1,
      ArrowRight: reachable + 1,
      Home: 0,
      End: bars.length - 1,
    }[event.key];
    if (target === undefined) return;
    event.preventDefault();
    const bar = event.currentTarget.children[target];
    if (bar instanceof HTMLElement) bar.focus();
  };

  return (
    <>
      <div className={`chart ${unit === "month" ? "year" : ""} ${bars.length >= MANY ? "many" : ""}`}>
        <div className="scale" aria-hidden="true">
          {lines.map((line) => (
            <span key={line} style={{ bottom: `${(line / top) * 100}%` }}>
              {axisLabel(line)}
            </span>
          ))}
        </div>
        <div className="plot">
          <div aria-hidden="true">
            {lines.map((line) => (
              <div
                key={line}
                className="grid-line"
                style={{ bottom: `${(line / top) * 100}%` }}
              />
            ))}
          </div>
          <div
            className="bars"
            role="group"
            aria-label="Barres, à parcourir avec les flèches"
            onKeyDown={move}
            onPointerLeave={() => setHovered(undefined)}
          >
            {bars.map((bar, index) => (
              <div
                key={bar.start}
                className={shown === index ? "bar shown" : "bar"}
                role="img"
                aria-label={describe(bar, names, unit)}
                tabIndex={index === reachable ? 0 : -1}
                onPointerEnter={() => setHovered(index)}
                onFocus={() => {
                  setEntry(index);
                  setFocused(index);
                }}
                onBlur={() => setFocused(undefined)}
              >
                {bar.totalMs > 0 && bars.length <= MANY && (
                  <span className="bar-value">{valueLabel(bar.totalMs, unit)}</span>
                )}
                {bar.totalMs > 0 && (
                  <div
                    className="stack"
                    style={{ height: `${(bar.totalMs / top) * 100}%` }}
                  >
                    {bar.parts.map(
                      (part, series) =>
                        part > 0 && (
                          <div
                            key={series}
                            className="segment"
                            data-series={colour(stats, series)}
                            style={{ flexGrow: part }}
                          />
                        ),
                    )}
                  </div>
                )}
              </div>
            ))}
          </div>
          {shown !== undefined && bars[shown] && (
            <Bubble
              stats={stats}
              names={names}
              bar={bars[shown]}
              place={(shown + 0.5) / bars.length}
            />
          )}
        </div>
        <div className="bar-names" aria-hidden="true">
          {bars.map((bar) => (
            <span key={bar.start}>{barLabel(bar.start, unit, bars.length)}</span>
          ))}
        </div>
      </div>
      <ul className="legend">
        {names.map((name, series) => (
          <li key={name + String(series)} title={name}>
            <span className="swatch" data-series={colour(stats, series)} />
            <span className="cut">{name}</span>
          </li>
        ))}
      </ul>
      <Table stats={stats} names={names} />
    </>
  );
}

type Bar = Stats["bars"][number];

/** A year has no room for the minutes: they are in the bubble. */
const valueLabel = (ms: number, unit: Stats["unit"]) =>
  unit === "month" && ms >= 3_600_000
    ? `${Math.floor(ms / 3_600_000)}\u00a0h`
    : shortDuration(ms);

function describe(bar: Bar, names: string[], unit: Stats["unit"]) {
  const parts = bar.parts.flatMap((part, series) =>
    part > 0 ? [`${names[series]} ${exactDuration(part)}`] : [],
  );
  const total = bar.totalMs > 0 ? exactDuration(bar.totalMs) : "rien";
  return [`${barName(bar.start, unit)} : ${total}`, ...parts].join(". ");
}

/** On the side with the most room, so that it never leaves the chart. */
function Bubble(props: {
  stats: Stats;
  names: string[];
  bar: Bar;
  place: number;
}) {
  const { stats, bar, place, names } = props;
  const side =
    place < 0.5
      ? { left: `min(calc(${place * 100}% + 28px), calc(100% - 232px))` }
      : { right: `min(calc(${(1 - place) * 100}% + 28px), calc(100% - 232px))` };
  return (
    <div className="bubble" style={side} aria-hidden="true">
      <p>
        <strong>{barName(bar.start, stats.unit)}</strong>
      </p>
      {bar.totalMs === 0 ? (
        "Rien de compté"
      ) : (
        <ul>
          {bar.parts.map(
            (part, series) =>
              part > 0 && (
                <li key={series}>
                  <span className="swatch" data-series={colour(stats, series)} />
                  <span className="cut">{names[series]}</span>
                  <span>{exactDuration(part)}</span>
                </li>
              ),
          )}
          {bar.parts.filter((part) => part > 0).length > 1 && (
            <li>
              <span>Total</span>
              <strong>{exactDuration(bar.totalMs)}</strong>
            </li>
          )}
        </ul>
      )}
    </div>
  );
}

/** The same content, for a screen reader. */
function Table({ stats, names }: { stats: Stats; names: string[] }) {
  return (
    <div className="sr-only">
      <table>
        <caption>
          Temps de jeu par {stats.unit === "day" ? "jour" : "mois"} et par jeu
        </caption>
        <thead>
          <tr>
            <th scope="col">{stats.unit === "day" ? "Jour" : "Mois"}</th>
            {names.map((name, series) => (
              <th key={series} scope="col">
                {name}
              </th>
            ))}
            <th scope="col">Total</th>
          </tr>
        </thead>
        <tbody>
          {stats.bars.map((bar) => (
            <tr key={bar.start}>
              <th scope="row">{barName(bar.start, stats.unit)}</th>
              {bar.parts.map((part, series) => (
                <td key={series}>{exactDuration(part)}</td>
              ))}
              <td>{exactDuration(bar.totalMs)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
