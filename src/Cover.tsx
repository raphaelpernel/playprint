import type { ReactNode } from "react";
import { initials } from "./format";

/** The picture of a game. Until covers exist, its initials: a cover will take
 *  this place without changing anything around it. */
export function Cover(props: { title: string; children?: ReactNode }) {
  return (
    <div className="cover">
      <span aria-hidden="true">{initials(props.title)}</span>
      {props.children}
    </div>
  );
}
