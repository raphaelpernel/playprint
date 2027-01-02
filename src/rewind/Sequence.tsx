import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent,
} from "react";
import type { Rewind } from "../api";
import { headlineParts } from "../format";
import { widthInEms } from "../overview/scale";
import type { ShareFigures } from "../share/figures";
import { factText } from "../share/words";
import { useStill } from "../ui/useStill";
import { Drawing, type Growing } from "./Drawing";
import { LastCard } from "./LastCard";
import { Podium } from "./Podium";
import {
  daysText,
  gamesText,
  hiddenText,
  spoken,
  titleOf,
  viewsOf,
  yearLine,
  yearOf,
  type View,
} from "./words";

/** The Rewind itself, over the whole window. Its figures were read once: whatever is
 *  played or happens to the clock meanwhile, they stay. */
export function Sequence(props: {
  rewind: Rewind;
  nickname: string | null;
  /** Back from the card of this year: its last view. */
  back: number | undefined;
  onShare: (year: number) => void;
  onClose: () => void;
  onPlaying: (playing: boolean) => void;
}) {
  const { rewind, back, onClose, onPlaying } = props;
  const { years } = rewind;
  const [year, setYear] = useState(() =>
    Math.max(0, back === undefined ? years.length - 1 : years.findIndex((one) => yearOf(one) === back)),
  );
  const [asked, setAsked] = useState<View>(back === undefined ? "year" : "print");
  const [chosen, setChosen] = useState<number>();
  /** Under the mouse, since it last moved over it: only while its row stays there. What
   *  is chosen, or whatever changes the rows, lets it go. */
  const [pointed, setPointed] = useState<number>();
  const [open, setOpen] = useState(false);
  const still = useStill();
  const figures = years[year] as ShareFigures;
  const views = viewsOf(figures);
  // Another year may have no anecdote.
  const view = views.includes(asked) ? asked : "podium";
  const at = views.indexOf(view);

  useLayoutEffect(() => {
    onPlaying(true);
    return () => onPlaying(false);
  }, [onPlaying]);

  // A row that leaves the page says nothing: the hover ends with what showed it.
  const rows = `${view} ${year} ${open}`;
  const [shownRows, setShownRows] = useState(rows);
  if (shownRows !== rows) {
    setShownRows(rows);
    setPointed(undefined);
  }
  useEffect(() => {
    // Nor does one that moved with the size of the window, or that nobody sees.
    const letGo = () => setPointed(undefined);
    addEventListener("resize", letGo);
    addEventListener("blur", letGo);
    document.addEventListener("visibilitychange", letGo);
    return () => {
      removeEventListener("resize", letGo);
      removeEventListener("blur", letGo);
      document.removeEventListener("visibilitychange", letGo);
    };
  }, []);

  const stage = useRef<HTMLDivElement>(null);
  const drawing = useRef<Growing>(null);
  const card = useRef<Growing>(null);
  const more = useRef<HTMLButtonElement>(null);
  const said = useRef<HTMLParagraphElement>(null);

  const last = view === "print";
  /** What draws itself on the screen: false when it was already whole. */
  const finish = () => (last ? card : drawing).current?.finish() ?? false;
  const go = (next: View | undefined) => {
    if (!next) return;
    // On its way out of sight, the drawing stops by itself: see `Scene.leave`.
    if (last || next !== "print") finish();
    setAsked(next);
  };
  /** A key or a click beside the buttons: a drawing in progress ends first. */
  const advance = () => {
    if (!finish()) go(views[at + 1]);
  };
  const close = () => {
    setOpen(false);
    more.current?.focus();
  };

  const onKey = (event: KeyboardEvent) => {
    const { key } = event;
    const target = event.target instanceof Element ? event.target : null;
    if (event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
    const inYears = target?.closest("select");
    // Over the Rewind, a question takes the keys.
    if (document.querySelector(".dialog")) return;
    // Escape closes an open list of years by itself.
    if (inYears && (key !== "Escape" || isOpen(inYears))) return;
    if (key === "Escape") {
      if (event.repeat) return;
      if (view === "podium" && open) close();
      else onClose();
    } else if (key === "ArrowRight" || key === "ArrowLeft" || (key === " " && !target?.closest("button"))) {
      event.preventDefault();
      if (event.repeat) return;
      if (key === "ArrowLeft") go(views[at - 1]);
      else advance();
    }
  };
  const keys = useRef(onKey);
  useLayoutEffect(() => {
    keys.current = onKey;
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => keys.current(event);
    addEventListener("keydown", listen);
    return () => removeEventListener("keydown", listen);
  }, []);

  const onClick = (event: MouseEvent) => {
    const target = event.target as Element;
    if (!target.closest("button, select, .podium-tail, .rewind-bar, .rewind-foot")) advance();
  };

  // The page that opened this one is gone, and so may be the button that was pressed.
  const first = useRef(true);
  useLayoutEffect(() => {
    const opening = first.current;
    first.current = false;
    const active = document.activeElement;
    if (!opening && active && stage.current?.contains(active)) return;
    const wanted = opening && back !== undefined ? document.getElementById("rewind-next") : null;
    (wanted ?? stage.current)?.focus({ preventScroll: true });
  }, [view, year, back]);

  // Written after the page, so that a screen reader sees it change: once a view.
  useEffect(() => {
    if (said.current) said.current.textContent = spoken(view, figures, rewind);
  }, [view, figures, rewind]);

  const factMonth = figures.fact ? Number(figures.fact.day.slice(5, 7)) - 1 : undefined;
  const lit = pointed ?? chosen;
  const focus = useMemo(
    () =>
      view === "podium" && lit !== undefined
        ? { game: lit }
        : view === "fact" && factMonth !== undefined
          ? { zone: factMonth }
          : undefined,
    [view, lit, factMonth],
  );

  return (
    <div className="rewind" data-view={view} data-still={still || undefined} onClick={onClick}>
      <p className="sr-only" role="status" ref={said} />
      <div
        className="rewind-stage"
        ref={stage}
        tabIndex={-1}
        role="group"
        aria-label={`Rewind ${yearOf(figures)}`}
      >
        <header className="rewind-bar">
          <nav className="rewind-steps" aria-label="Étapes">
            {views.map((one, index) => (
              <button
                key={one}
                type="button"
                id={`rewind-step-${one}`}
                aria-label={`${index + 1} : ${titleOf(one, figures)}`}
                aria-current={one === view ? "step" : undefined}
                onClick={() => go(one)}
              />
            ))}
          </nav>
          {years.length > 1 && (
            <select
              id="rewind-year"
              aria-label="Année"
              value={year}
              onChange={(event) => {
                setYear(Number(event.target.value));
                setChosen(undefined);
                setOpen(false);
              }}
            >
              {years.map((one, index) => (
                <option key={one.from} value={index}>
                  {yearOf(one)}
                </option>
              ))}
            </select>
          )}
          {!last && (
            <button type="button" id="rewind-card" className="rewind-button" onClick={() => go("print")}>
              Voir ma carte
            </button>
          )}
          <button type="button" id="rewind-close" className="rewind-button" onClick={onClose}>
            Fermer
          </button>
        </header>

        <div className="rewind-scene" hidden={last}>
          <Drawing ref={drawing} year={figures} focus={focus} still={still} grows={view === "year"} away={last} />
          {view === "year" && <YearWords key={year} figures={figures} today={rewind.today} />}
          {view === "podium" && (
            <Podium
              key={year}
              figures={figures}
              chosen={chosen}
              onChoose={(rank) => {
                setChosen(rank);
                setPointed(undefined);
              }}
              onPoint={setPointed}
              open={open}
              onOpen={setOpen}
              more={more}
            />
          )}
          {view === "fact" && <FactWords key={year} figures={figures} />}
        </div>
        {last && (
          <div className="rewind-last">
            <h1 className="sr-only">{titleOf("print", figures)}</h1>
            <LastCard
              ref={card}
              figures={figures}
              choice={rewind.choice}
              nickname={props.nickname}
              still={still}
            />
            <p className="rewind-hidden">{hiddenText(figures, rewind.hidden)}</p>
          </div>
        )}

        <footer className="rewind-foot">
          {at > 0 && (
            <button type="button" id="rewind-before" className="rewind-button" onClick={() => go(views[at - 1])}>
              Précédent
            </button>
          )}
          {!last && <p>Flèches ou clic pour avancer</p>}
          {/* The same button all along: the focus stays on it. */}
          <button
            type="button"
            id="rewind-next"
            className="rewind-button solid"
            onClick={() => (last ? props.onShare(yearOf(figures)) : go(views[at + 1]))}
          >
            {last ? "Partager" : "Suivant"}
          </button>
        </footer>
      </div>
    </div>
  );
}

/** Not every engine knows `:open`: then the list counts as closed. */
function isOpen(list: Element): boolean {
  try {
    return list.matches(":open");
  } catch {
    return false;
  }
}

function YearWords({ figures, today }: { figures: ShareFigures; today: string }) {
  const parts = headlineParts(figures.totalMs);
  return (
    <div className="rewind-words">
      <h1 className="rewind-kicker rise">
        {titleOf("year", figures)} · {yearOf(figures)}
      </h1>
      <p className="rewind-total rise" style={{ "--ems": widthInEms(parts) } as CSSProperties}>
        <span>
          {parts.map((part, index) => (index % 2 === 0 ? part : <small key={index}>{part}</small>))}
        </span>
      </p>
      <p className="rewind-counts rise">
        <span>{daysText(figures)}</span>
        <span>{gamesText(figures)}</span>
      </p>
      <p className="rewind-line rise">{yearLine(figures, today)}</p>
    </div>
  );
}

function FactWords({ figures }: { figures: ShareFigures }) {
  const fact = factText(figures);
  return (
    <div className="rewind-words">
      <h1 className="rewind-kicker rise">{titleOf("fact", figures)}</h1>
      <p className="rewind-said rise">{fact?.said}.</p>
      <p className="rewind-line rise">{fact?.detail}</p>
    </div>
  );
}
