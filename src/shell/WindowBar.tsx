import { useEffect, useState } from "react";
import { appWindow, onMaximizeHovered } from "../api";
import { Icon } from "../icons";

/** Takes the place of the title bar of Windows. Moving the window and the
 *  double click come from `data-tauri-drag-region`. */
export function WindowBar() {
  const [maximized, setMaximized] = useState(false);
  const [hovered, setHovered] = useState(false);

  useEffect(() => {
    const read = () => void appWindow().isMaximized().then(setMaximized);
    read();
    const listening = [appWindow().onResized(read), onMaximizeHovered(setHovered)];
    return () => {
      for (const one of listening) void one.then((stop) => stop());
    };
  }, []);

  return (
    <div className="window-bar" role="group" aria-label="Fenêtre">
      <div className="drag" data-tauri-drag-region />
      <button
        type="button"
        aria-label="Réduire"
        onClick={() => void appWindow().minimize()}
      >
        <Icon name="minimize" size={16} />
      </button>
      <button
        type="button"
        className={hovered ? "hovered" : undefined}
        aria-label={maximized ? "Restaurer" : "Agrandir"}
        onClick={() => void appWindow().toggleMaximize()}
      >
        <Icon name={maximized ? "restore" : "maximize"} size={14} />
      </button>
      <button
        type="button"
        className="close"
        aria-label="Fermer"
        onClick={() => void appWindow().close()}
      >
        <Icon name="close" size={16} />
      </button>
    </div>
  );
}
