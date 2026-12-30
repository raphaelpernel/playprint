import { useEffect, useRef, useState } from "react";
import { setNickname } from "../api";
import { lengthOf, LONGEST } from "../nickname";

/** Long enough to finish a word, short enough to be "at once". */
const PAUSE_MS = 400;

/** Saved while it is written. What cannot be saved gives way to the real one. */
export function Nickname({ name }: { name: string | null }) {
  /** What is being written, until it is the real one. */
  const [draft, setDraft] = useState<string>();
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const waiting = useRef<string>(undefined);
  const timer = useRef<number>(undefined);
  const queue = useRef(Promise.resolve());

  const save = () => {
    clearTimeout(timer.current);
    const text = waiting.current;
    if (text === undefined) return;
    waiting.current = undefined;
    queue.current = queue.current.then(() =>
      setNickname(text).then(
        () => setSaved(true),
        (reason: unknown) => {
          setError(String(reason));
          setDraft(undefined);
        },
      ),
    );
  };

  const flush = useRef(save);
  useEffect(() => {
    flush.current = save;
  });
  // Leaving the screen in the middle of a word keeps it.
  useEffect(() => () => flush.current(), []);

  const write = (text: string, composing: boolean) => {
    setDraft(text);
    setSaved(false);
    clearTimeout(timer.current);
    const long = lengthOf(text) > LONGEST;
    setError(long ? `${LONGEST} caractères au maximum. Rien n’est changé pour l’instant.` : "");
    waiting.current = long || composing ? undefined : text;
    if (waiting.current !== undefined) timer.current = window.setTimeout(save, PAUSE_MS);
  };

  const leave = () => {
    save();
    void queue.current.then(() => {
      // Something else may be written since.
      if (waiting.current === undefined && document.activeElement?.id !== "nickname") {
        setDraft(undefined);
        if (draft !== undefined && lengthOf(draft) > LONGEST) setError("");
      }
    });
  };

  return (
    <div className="setting nickname">
      <div className="setting-words">
        <p className="setting-title">
          <label htmlFor="nickname">Pseudo</label>
        </p>
        <p className="setting-about" id="nickname-about">
          Facultatif. Il s’affiche en bas du menu et ne quitte pas ce PC.
        </p>
        <p className={error ? "failure-text" : "saved"} role="status">
          {error || (saved && "Enregistré")}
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
          aria-describedby="nickname-about"
          onChange={(event) =>
            write(event.target.value, (event.nativeEvent as InputEvent).isComposing)
          }
          onCompositionEnd={(event) => write(event.currentTarget.value, false)}
          onKeyDown={(event) => {
            if (event.key === "Enter") save();
          }}
          onBlur={leave}
        />
      </span>
    </div>
  );
}
