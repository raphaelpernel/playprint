import type { Period } from "../api";
import { Icon } from "../icons";

const KINDS = [
  { kind: "week", name: "7 jours" },
  { kind: "month", name: "Mois" },
  { kind: "year", name: "Année" },
] as const;

export function PeriodPicker(props: {
  period: Period;
  /** Oldest first. */
  years: number[];
  onChange: (period: Period) => void;
}) {
  const { period, years, onChange } = props;
  const latest = years.at(-1) ?? 0;
  return (
    <div className="hero-tools">
      {period.kind === "year" && years.length > 1 && (
        <div className="years" role="group" aria-label="Année affichée">
          <Step year={period.year - 1} years={years} onChange={onChange} />
          <span aria-live="polite">{period.year}</span>
          <Step year={period.year + 1} years={years} next onChange={onChange} />
        </div>
      )}
      <fieldset className="picker">
        <legend className="sr-only">Période</legend>
        {KINDS.map(({ kind, name }) => (
          <label key={kind} data-label={name}>
            <input
              type="radio"
              className="sr-only"
              name="period"
              checked={period.kind === kind}
              onChange={() =>
                onChange(kind === "year" ? { kind, year: latest } : { kind })
              }
            />
            {name}
          </label>
        ))}
      </fieldset>
    </div>
  );
}

function Step(props: {
  year: number;
  years: number[];
  next?: boolean;
  onChange: (period: Period) => void;
}) {
  const possible = props.years.includes(props.year);
  return (
    // Not disabled at the end: the button would lose the keyboard focus.
    <button
      type="button"
      aria-disabled={!possible}
      aria-label={props.next ? "Année suivante" : "Année précédente"}
      onClick={() => {
        if (possible) props.onChange({ kind: "year", year: props.year });
      }}
    >
      <Icon name={props.next ? "right" : "left"} size={18} />
    </button>
  );
}
