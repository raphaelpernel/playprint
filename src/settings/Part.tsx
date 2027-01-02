import type { ReactNode } from "react";

/** A subject of Réglages: its name on the left, its choices on the right. */
export function Part(props: { id: string; title: string; children: ReactNode }) {
  return (
    <section aria-labelledby={props.id}>
      <h2 id={props.id} tabIndex={-1}>
        {props.title}
      </h2>
      <div>{props.children}</div>
    </section>
  );
}
