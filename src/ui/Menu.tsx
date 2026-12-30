import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Icon, type IconName } from "../icons";

export interface Action {
  icon: IconName;
  name: string;
  id?: string;
  run: () => void;
}

/** A round button that opens a list of actions, with the usual keys. */
export function Menu(props: { label: string; actions: Action[] }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const items = () => [
    ...(box.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? []),
  ];

  useEffect(() => {
    if (!open) return;
    box.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
    const outside = (event: PointerEvent) => {
      if (!box.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open]);

  const close = () => {
    setOpen(false);
    button.current?.focus();
  };

  const move = (event: KeyboardEvent) => {
    if (!open) return;
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const next = {
      ArrowDown: at + 1,
      ArrowUp: at - 1,
      Home: 0,
      End: all.length - 1,
    }[event.key];
    if (next !== undefined) {
      event.preventDefault();
      all.at(next % all.length)?.focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      close();
    } else if (event.key === "Tab") {
      setOpen(false);
    }
  };

  return (
    <div className="menu" ref={box} onKeyDown={move}>
      <button
        ref={button}
        type="button"
        className="menu-button"
        aria-label={props.label}
        title={props.label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Icon name="dots" />
      </button>
      {open && (
        <div className="menu-list" role="menu" aria-label={props.label}>
          {props.actions.map((action) => (
            <button
              key={action.name}
              id={action.id}
              type="button"
              role="menuitem"
              tabIndex={-1}
              onClick={() => {
                // The button first: a dialog gives the focus back to it.
                close();
                action.run();
              }}
            >
              <Icon name={action.icon} />
              {action.name}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
