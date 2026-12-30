import type { ReactNode } from "react";
import { Icon, type IconName } from "../icons";

/** Something to know, in the page. An error is also read out at once. */
export function Notice(props: {
  icon?: IconName;
  tone?: "info" | "check" | "error";
  children: ReactNode;
  action?: ReactNode;
}) {
  const { tone = "info" } = props;
  return (
    <div className="notice" data-tone={tone} role={tone === "error" ? "alert" : undefined}>
      <Icon name={props.icon ?? (tone === "info" ? "info" : "alert")} />
      <div>{props.children}</div>
      {props.action}
    </div>
  );
}
