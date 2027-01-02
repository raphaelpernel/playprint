import { useLayoutEffect, useRef, useState } from "react";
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

  // The background of the chosen period is one element that goes from label to
  // label. It only exists once measured: at first display it cannot move.
  const picker = useRef<HTMLFieldSetElement>(null);
  const [thumb, setThumb] = useState<{ translate: string; width: number }>();
  useLayoutEffect(() => {
    const chosen = picker.current?.querySelector<HTMLElement>("label:has(:checked)");
    if (!chosen) return;
    const place = () => {
      const next = { translate: `${chosen.offsetLeft}px`, width: chosen.offsetWidth };
      setThumb((before) =>
        before?.translate === next.translate && before.width === next.width ? before : next,
      );
    };
    place();
    // A label changes its width when its font arrives.
    const watch = new ResizeObserver(place);
    watch.observe(chosen);
    return () => watch.disconnect();
  }, [period.kind]);
  return (
    <div className="hero-tools">
      {period.kind === "year" && years.length > 1 && (
        <div className="years" role="group" aria-label="Année affichée">
          <Step year={period.year - 1} years={years} onChange={onChange} />
          <span aria-live="polite">{period.year}</span>
          <Step year={period.year + 1} years={years} next onChange={onChange} />
        </div>
      )}
      <fieldset className="picker" ref={picker}>
        <legend className="sr-only">Période</legend>
        {thumb && <span className="picker-thumb" style={thumb} aria-hidden="true" />}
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
