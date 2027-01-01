import { useEffect, useId, useRef, useState } from "react";
import {
  keepOpen,
  onClosingChanged,
  onOverviewChanged,
  quitAnyway,
  readClosing,
  type Question,
} from "../api";
import { Dialog } from "../ui/Dialog";
import { closingText } from "./closingText";

/** "Quitter" was pressed near the clock, and closing would lose hours. Beside the
 *  page and not in it: whatever it shows, the question comes over. The tracking goes
 *  on behind, so an answer may wait. */
export function Closing() {
  const [question, setQuestion] = useState<Question | null>(null);
  const [failure, setFailure] = useState("");
  const isAsked = useRef(false);
  const words = useId();

  useEffect(() => {
    let asked = 0;
    let shown = 0;
    const read = () => {
      const mine = ++asked;
      readClosing().then(
        (next) => {
          // Answers may cross: an older one never replaces a newer one.
          if (mine < shown) return;
          shown = mine;
          isAsked.current = Boolean(next);
          setQuestion(next);
          if (!next) setFailure("");
        },
        () => undefined,
      );
    };
    read();
    const listening = [
      onClosingChanged(read),
      // The time grows with the session, or everything was written at last.
      onOverviewChanged(() => void (isAsked.current && read())),
    ];
    return () => {
      for (const one of listening) void one.then((stop) => stop());
    };
  }, []);

  const isOpen = question !== null;
  useEffect(() => {
    if (!isOpen) return;
    // After a click beside the buttons, Enter still means the first one.
    const answer = (event: KeyboardEvent) => {
      if (event.key === "Enter" && document.activeElement === document.body) keep();
    };
    document.addEventListener("keydown", answer);
    return () => document.removeEventListener("keydown", answer);
  }, [isOpen]);

  if (!question) return null;
  const text = closingText(question.lostMs);
  return (
    <Dialog title={text.title} describedBy={words} onClose={keep}>
      <div id={words} className="dialog-words">
        <p>
          {text.before}
          {text.time && <strong>{text.time}</strong>}
          {text.after}
        </p>
        {text.help && <p>{text.help}</p>}
      </div>
      {/* Only the good news is read out: the time changes too often. */}
      <p className="sr-only" role="status">
        {question.lostMs === 0 && `${text.title}. ${text.before}`}
      </p>
      <p className="failure-text" role="alert">
        {failure}
      </p>
      <div className="dialog-end">
        <button
          type="button"
          id="quit-anyway"
          className={question.lostMs === 0 ? "button" : "button danger-outline"}
          onClick={() => {
            quitAnyway().catch((reason: unknown) => setFailure(String(reason)));
          }}
        >
          {text.quit}
        </button>
        <button type="button" id="keep-open" data-first className="button primary" onClick={keep}>
          Garder Playprint ouvert
        </button>
      </div>
    </Dialog>
  );
}

const keep = () => void keepOpen();
