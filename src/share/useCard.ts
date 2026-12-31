import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  openCard,
  readShareFigures,
  setCardChoice,
  setHiddenGames,
  type CardChoice,
  type OpenCard,
  type Period,
} from "../api";
import { useAllArt } from "../covers";
import { lengthOf, LONGEST } from "../nickname";
import { useShownTheme } from "../theme";
import { TOP, type ShareFigures } from "./figures";
import type { CardRequest } from "./file";
import { nextNumber, words } from "./maker";
import { coverAddresses } from "./pictures";
import { shelf } from "./shelf";
import { emptyText } from "./words";

/** Long enough to finish a word before it is written on the disk. */
const PAUSE_MS = 400;

/** Figures come in a few milliseconds: so long means that something holds them. */
const PATIENCE_MS = 5_000;
const LATE = "Les chiffres tardent à venir. Réessaie dans un instant.";
/** A game just hidden leaves the drawing with the new figures, or without them after
 *  this. Three images of the screen: less would make every choice blink. */
const COVER_MS = 50;

/** One write after the other, across visits: the last choice is the last one kept,
 *  and a card that opens reads what the one before wrote. */
let writes = Promise.resolve();
const write = (work: () => Promise<unknown>, done: (failure: string) => void) => {
  writes = writes.then(work).then(
    () => done(""),
    (error: unknown) => done(words(error)),
  );
};

/** The card of a period: its figures, which only move on `refresh`, and what the
 *  player chooses, which the card obeys at once and Rust keeps afterwards. */
export function useCard(period: Period, settingsName: string | null) {
  const [card, setCard] = useState<OpenCard>();
  const [hidden, setHidden] = useState<ReadonlySet<number>>(new Set());
  const [choice, setChoice] = useState<CardChoice>();
  const [read, setRead] = useState<ShareFigures>();
  /** The figures on the screen are not the ones of the last choice yet. */
  const [waiting, setWaiting] = useState(true);
  const [failure, setFailure] = useState("");
  const [unkept, setUnkept] = useState({ hidden: "", choice: "" });
  const [load, setLoad] = useState(() => shelf());
  /** The new figures were not there in time. */
  const [late, setLate] = useState(false);
  const theme = useShownTheme();
  const art = useAllArt();

  /** Of the last question: an older answer that comes late is left out. */
  const turn = useRef(0);
  const cover = useRef<ReturnType<typeof setTimeout>>(undefined);
  const ask = useCallback(
    (question: () => Promise<ShareFigures>) => {
      const mine = ++turn.current;
      setWaiting(true);
      setFailure("");
      /** The first end is the only one. */
      const end = (figures: ShareFigures | undefined, failed: string) => {
        if (mine !== turn.current) return;
        turn.current++;
        clearTimeout(cover.current);
        cover.current = undefined;
        setLate(false);
        setRead(figures);
        setFailure(failed);
        setWaiting(false);
      };
      cover.current ??= setTimeout(() => setLate(true), COVER_MS);
      const patience = setTimeout(() => end(undefined, LATE), PATIENCE_MS);
      question()
        .then(
          (figures) => end(figures, ""),
          (error: unknown) => end(undefined, words(error)),
        )
        .finally(() => clearTimeout(patience));
    },
    [],
  );

  const last = useRef<Promise<OpenCard>>(undefined);
  /** The number of the last opening that worked: figures are asked of its reading. */
  const opening = useRef(Promise.resolve(0));
  /** `keep` is what the player chose on this screen, which may not be on the disk. */
  const open = useCallback(
    (keep: ReadonlySet<number> | undefined) => {
      const number = nextNumber();
      const opened = writes.then(() => openCard(number, period));
      const before = opening.current;
      opening.current = opened.then(
        () => number,
        () => before,
      );
      ask(async () => {
        const next = await opened;
        // Opened again, or left: nobody waits for this one.
        if (opened !== last.current) return new Promise<never>(() => undefined);
        setCard(next);
        if (!keep) {
          setHidden(new Set(next.hidden));
          setChoice(next.choice);
        }
        return readShareFigures(number, period, keep ? [...keep] : next.hidden);
      });
      last.current = opened;
    },
    [ask, period],
  );
  const forget = useCallback(() => {
    turn.current++;
    clearTimeout(cover.current);
    cover.current = undefined;
    last.current = undefined;
  }, []);
  useEffect(() => {
    open(undefined);
    return forget;
  }, [open, forget]);

  const hide = (next: ReadonlySet<number>) => {
    setHidden(next);
    ask(async () => readShareFigures(await opening.current, period, [...next]));
    write(
      () => setHiddenGames([...next]),
      (failed) => setUnkept((before) => ({ ...before, hidden: failed })),
    );
  };

  const later = useRef<{ timer: ReturnType<typeof setTimeout>; now: () => void }>(undefined);
  const choose = (next: CardChoice, pause = 0) => {
    setChoice(next);
    clearTimeout(later.current?.timer);
    const now = () => {
      later.current = undefined;
      write(
        () => setCardChoice(next),
        (failed) => setUnkept((before) => ({ ...before, choice: failed })),
      );
    };
    if (pause) later.current = { timer: setTimeout(now, pause), now };
    else now();
  };
  // Leaving the screen in the middle of a word keeps it.
  useEffect(
    () => () => {
      clearTimeout(later.current?.timer);
      later.current?.now();
    },
    [],
  );

  const name = choice?.nickname ?? settingsName ?? "";
  /** False when it is too long: the card keeps the one before. */
  const rename = (written: string) => {
    if (!choice || lengthOf(written) > LONGEST) return false;
    const nickname = written.trim();
    choose({ ...choice, nickname: nickname === (settingsName ?? "") ? null : nickname }, PAUSE_MS);
    return true;
  };

  // The same object as long as the card is the same: anything new drops an image.
  const nickname = (choice?.withNickname && name) || null;
  const withCovers = choice?.covers === true;
  const addresses = JSON.stringify(
    withCovers && read
      ? read.games.slice(0, TOP).map(({ id }) => [id, coverAddresses(art.get(id))])
      : [],
  );
  const covers = useMemo(() => {
    const known = new Map(JSON.parse(addresses) as [number, string[]][]);
    return (game: number) => known.get(game) ?? [];
  }, [addresses]);
  const request = useMemo<CardRequest | undefined>(
    () => read && { figures: read, theme, nickname, covers, load },
    [read, theme, nickname, covers, load],
  );

  // Seen at once, without waiting for anything: the words go with this drawing.
  const stale = read?.games.some(({ id }) => hidden.has(id)) === true;

  return {
    card,
    hidden,
    choice,
    name,
    /** What is on the screen, even during `waiting`: see `stale` and `covered`. */
    request,
    /** What may leave: nothing while the figures are on their way. */
    ready: waiting || !read || emptyText(read) ? undefined : request,
    /** It still has a game that was just hidden: none of its words may be said. */
    stale,
    /** Nor may it be seen any longer. */
    covered: stale && late,
    theme,
    waiting,
    failure,
    unkept: unkept.hidden || unkept.choice,
    hide,
    choose,
    rename,
    refresh: () => {
      setLoad(() => shelf());
      // The first opening may be what failed: then the kept choices are read again.
      open(card && hidden);
    },
  };
}
