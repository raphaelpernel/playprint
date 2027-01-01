import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as KeyPress,
} from "react";
import {
  keepOpen,
  onClosingChanged,
  onOverviewChanged,
  quitAnyway,
  readClosing,
  type Question,
} from "../api";
import { Dialog } from "../ui/Dialog";
import { SECOND_CLICK_MS, swallowRestOfClick } from "../ui/restOfClick";
import { closingText } from "./closingText";

/** More than the session adds between two readings: another loss than the one read. */
const MUCH_MORE_MS = 10_000;

/** Whether what was read, and what a press in progress meant, is over. */
const isNew = (before: Question | null, next: Question | null) =>
  next !== null &&
  (before?.number !== next.number ||
    (next.lostMs > 0 && before.lostMs === 0) ||
    next.lostMs > before.lostMs + MUCH_MORE_MS);

/** "Quitter" was pressed near the clock, and closing would lose hours. Beside the
 *  page and not in it: whatever it shows, the question comes over. The tracking goes
 *  on behind, so an answer may wait. */
export function Closing() {
  const [question, setQuestion] = useState<Question | null>(null);
  /** Each loss to read is a round: an answer is only for its own. */
  const [round, setRound] = useState(0);
  const [readyRound, setReadyRound] = useState(0);
  const [failure, setFailure] = useState("");
  const [isLeaving, setIsLeaving] = useState(false);
  /** What is read out once the last try failed. */
  const [refusal, setRefusal] = useState("");
  /** What is on the screen, for the next reading. */
  const current = useRef<Question | null>(null);
  const order = useRef({ asked: 0, shown: 0 });
  /** The press in progress on the button that quits: in which round, and whether the
   *  button took presses then. */
  const press = useRef<{ round: number; counts: boolean } | null>(null);
  const words = useId();

  const read = useCallback(async () => {
    const mine = ++order.current.asked;
    const next = await readClosing();
    // Answers may cross: an older one never replaces a newer one.
    if (mine < order.current.shown) return;
    order.current.shown = mine;
    if (isNew(current.current, next)) setRound((last) => last + 1);
    current.current = next;
    setQuestion(next);
    if (!next) {
      setFailure("");
      setRefusal("");
    }
  }, []);

  useEffect(() => {
    const again = () => void read().catch(() => undefined);
    again();
    const listening = [
      onClosingChanged(again),
      // The time grows with the session, or everything was written at last.
      onOverviewChanged(() => current.current && again()),
    ];
    return () => {
      for (const one of listening) void one.then((stop) => stop());
    };
  }, [read]);

  const isOpen = question !== null;
  useEffect(() => {
    if (!isOpen) return;
    // After a click beside the buttons, Enter still means the first one.
    const answer = (event: KeyboardEvent) => {
      if (event.key === "Enter" && !event.repeat && document.activeElement === document.body) keep();
    };
    document.addEventListener("keydown", answer);
    return () => document.removeEventListener("keydown", answer);
  }, [isOpen]);

  // "Quitter Playprint" becomes "Quitter quand même" at the same place, and a loss may
  // be another one than a moment ago. What is safe takes the focus again, and the
  // other button waits for the end of what the player was doing.
  useLayoutEffect(() => {
    if (round === 0) return;
    document.getElementById("keep-open")?.focus();
    swallowRestOfClick();
    const over = setTimeout(() => setReadyRound(round), SECOND_CLICK_MS);
    return () => clearTimeout(over);
  }, [round]);

  if (!question) return null;
  const text = closingText(question.lostMs);
  const isHeld = isLeaving || readyRound !== round;
  const begin = () => {
    press.current = { round, counts: !isHeld };
  };
  const quit = async () => {
    // Without any press, it is the click of a screen reader.
    const begun = press.current ?? { round, counts: true };
    press.current = null;
    if (isHeld || !begun.counts || begun.round !== round) return;
    setIsLeaving(true);
    setFailure("");
    setRefusal("");
    try {
      await quitAnyway(question.number, text.shownMs);
      // Still here: it was not possible, or the player kept it open. The new question is
      // on the screen before the button answers again.
      await read();
      if (current.current?.lostMs) {
        const said = closingText(current.current.lostMs);
        setRefusal(`${said.title}. ${said.before}${said.time}${said.after}`);
      }
    } catch (reason) {
      setFailure(String(reason));
    }
    setIsLeaving(false);
  };
  /** A key that is held was meant for what was there before. */
  const ignoreHeldKey = (event: KeyPress) => {
    if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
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
      <div className="dialog-end" onKeyDown={ignoreHeldKey}>
        <button
          type="button"
          id="quit-anyway"
          className={question.lostMs === 0 ? "button" : "button danger-outline"}
          aria-disabled={isHeld}
          onPointerDown={begin}
          onKeyDown={(event) => !event.repeat && begin()}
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
