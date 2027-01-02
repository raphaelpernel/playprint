import type { Update } from "../api";
import { progressOf, progressText } from "./updateText";

export function Progress({ phase }: { phase: Update["phase"] }) {
  const done = progressOf(phase);
  return (
    <div className="download">
      <progress
        aria-label="Téléchargement"
        aria-valuetext={progressText(phase)}
        {...(done !== undefined && { value: done })}
      />
      <span aria-hidden="true">{progressText(phase)}</span>
    </div>
  );
}

/** The notes come from the network: plain text only, already cut by Rust. */
export function Notes({ notes }: { notes: string[] }) {
  if (notes.length === 0) return null;
  return (
    <ul className="notes">
      {notes.map((note, index) => (
        <li key={index}>{note}</li>
      ))}
    </ul>
  );
}
