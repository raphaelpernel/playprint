import type { ReactNode } from "react";
import { Icon } from "../icons";
import { Logo } from "./Logo";

export type Screen = "overview" | "games" | "rewind" | "settings";

const ENTRIES = [
  { screen: "overview", name: "Aperçu", icon: "grid", selected: "gridFilled" },
  { screen: "games", name: "Jeux", icon: "gamepad", selected: "gamepadFilled" },
  { screen: "rewind", name: "Rewind", icon: "rewind", selected: "rewindFilled" },
  { screen: "settings", name: "Réglages", icon: "settings", selected: "settingsFilled" },
] as const;

export function Sidebar(props: {
  screen: Screen;
  onChange: (screen: Screen) => void;
  children: ReactNode;
}) {
  return (
    <div className="sidebar">
      <div className="brand" data-tauri-drag-region="deep">
        <Logo />
        Playprint
      </div>
      <nav className="nav" aria-label="Écrans">
        {ENTRIES.map((entry) => {
          const current = entry.screen === props.screen;
          return (
            <button
              key={entry.screen}
              type="button"
              id={`nav-${entry.screen}`}
              aria-current={current ? "page" : undefined}
              onClick={() => props.onChange(entry.screen)}
            >
              <Icon name={current ? entry.selected : entry.icon} />
              {entry.name}
            </button>
          );
        })}
      </nav>
      {props.children}
    </div>
  );
}
