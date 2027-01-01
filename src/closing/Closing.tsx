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
import { useHeldAfter } from "../ui/useHeldAfter";
import { closingText } from "./closingText";

/** "Quitter" was pressed near the clock, and closing would lose hours. Beside the
 *  page and not in it: whatever it shows, the question comes over. The tracking goes
 *  on behind, so an answer may wait. */
export function Closing() {
  const [question, setQuestion] = useState<Question | null>(null);
  const [failure, setFailure] = useState("");
  const [isLeaving, setIsLeaving] = useState(false);
  /** What is read out once the last try failed. */
  const [refusal, setRefusal] = useState("");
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
          if (!next) {
            setFailure("");
            setRefusal("");
          }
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

  // "Quitter Playprint" becomes "Quitter quand même" at the same place: a click
  // meant for the first must not accept a loss.
  const isHeld = useHeldAfter(question?.lostMs === 0);

  if (!question) return null;
  const text = closingText(question.lostMs);
  const quit = async () => {
    if (isLeaving || isHeld) return;
    setIsLeaving(true);
    setFailure("");
    setRefusal("");
    try {
      await quitAnyway(question.lostMs);
      // Still here: it was not possible, or the player kept it open.
      const next = await readClosing();
      if (next) setQuestion(next);
      if (next?.lostMs) {
        const said = closingText(next.lostMs);
        setRefusal(`${said.title}. ${said.before}${said.time}${said.after}`);
      }
    } catch (reason) {
      setFailure(String(reason));
    }
    setIsLeaving(false);
  };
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
      {/* The time changes too often to be read out each time. */}
      <p className="sr-only" role="status">
        {!isLeaving && (question.lostMs === 0 ? `${text.title}. ${text.before}` : refusal)}
      </p>
      <p className="going" role="status">
        {isLeaving && "Dernier essai d’enregistrement…"}
      </p>
      <p className="failure-text" role="alert">
        {failure}
      </p>
      <div className="dialog-end">
        <button
          type="button"
          id="quit-anyway"
          className={question.lostMs === 0 ? "button" : "button danger-outline"}
          aria-disabled={isLeaving || isHeld}
          onClick={() => void quit()}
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
