import { useEffect, useState, useSyncExternalStore } from "react";
import { setNickname } from "../api";
import { Writing } from "./writing";

/** Saved while it is written. What is refused stays, with the reason. */
export function Nickname({ name }: { name: string | null }) {
  const [writing] = useState(() => new Writing(setNickname));
  const { draft, error, saved } = useSyncExternalStore(writing.subscribe, writing.read);

  // Leaving the screen in the middle of a word keeps it.
  useEffect(() => () => writing.flush(), [writing]);

  return (
    <div className="setting nickname">
      <div className="setting-words">
        <p className="setting-title">
          <label htmlFor="nickname">Pseudo</label>
        </p>
        <p className="setting-about" id="nickname-about">
          Facultatif. Il s’affiche en bas du menu, et sur les cartes que tu partages si tu le choisis.
        </p>
        {error && (
          <p id="nickname-error" className="failure-text" role="alert">
            {error}
          </p>
        )}
        <p className="saved" role="status">
          {saved && "Enregistré"}
        </p>
      </div>
      <span className="field">
        <input
          id="nickname"
          type="text"
          dir="auto"
          autoComplete="off"
          spellCheck={false}
          placeholder="Aucun"
          value={draft ?? name ?? ""}
          aria-invalid={error !== ""}
          aria-describedby={error ? "nickname-error nickname-about" : "nickname-about"}
          onChange={(event) =>
            writing.write(event.target.value, (event.nativeEvent as InputEvent).isComposing)
          }
          onCompositionEnd={(event) => writing.write(event.currentTarget.value)}
          onKeyDown={(event) => {
            // These keys first belong to the input method, when it is open.
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Enter") writing.enter();
            if (event.key === "Escape") writing.cancel();
          }}
          onBlur={() => void writing.leave()}
        />
      </span>
    </div>
  );
}
