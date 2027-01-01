// @vitest-environment jsdom
/** The question about closing, over a page that has its own. */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Question } from "../api";
import { Dialog } from "../ui/Dialog";
import { Closing } from "./Closing";

let question: Question | null;
let asked: string[];
/** What `quit_anyway` was told, and what it leaves. */
let shown: unknown[];
let numbers: unknown[];
let onQuit: () => void | Promise<void>;
let root: Root;
const closeOther = vi.fn();

const settle = () => act(() => new Promise<void>((done) => void setTimeout(done, 5)));
const draw = async (hasOther = false) => {
  await act(async () =>
    root.render(
      <>
        <main className="content">
          <button type="button" id="page">
            Page
          </button>
        </main>
        {hasOther && (
          <Dialog title="Autre" onClose={closeOther}>
            <button type="button" id="other">
              Autre
            </button>
          </Dialog>
        )}
        <Closing />
      </>,
    ),
  );
  await settle();
};
const ask = async (lostMs: number, number = 1) => {
  question = { number, lostMs };
  await act(() => emit("closing-changed"));
  await settle();
};
const box = () => document.querySelector('[role="alertdialog"]');
/** As a browser does: Enter on a button clicks it, each time the key repeats. */
const press = async (key: string, repeat = false) => {
  await act(async () => {
    const target = document.activeElement ?? document.body;
    const goes = target.dispatchEvent(
      new KeyboardEvent("keydown", { key, repeat, bubbles: true, cancelable: true }),
    );
    if (goes && key === "Enter" && target instanceof HTMLButtonElement) target.click();
  });
  await settle();
};
/** The time during which a button that just came takes nothing. */
const holdOver = () => act(() => new Promise<void>((done) => void setTimeout(done, 750)));
const click = async (selector: string) => {
  await act(async () => document.querySelector<HTMLElement>(selector)?.click());
  await settle();
};

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  closeOther.mockClear();
  question = null;
  asked = [];
  shown = [];
  numbers = [];
  onQuit = () => undefined;
  mockWindows("main");
  mockIPC(
    async (command, args) => {
      if (command === "closing") return structuredClone(question);
      asked.push(command);
      if (command === "quit_anyway") {
        const sent = args as { number: number; shownMs: number };
        shown.push(sent.shownMs);
        numbers.push(sent.number);
        await onQuit();
      }
      if (command === "keep_open") {
        question = null;
        void emit("closing-changed");
      }
      return null;
    },
    { shouldMockEvents: true },
  );
  root = createRoot(document.body.appendChild(document.createElement("div")));
});

afterEach(async () => {
  await act(async () => root.unmount());
  document.body.innerHTML = "";
  clearMocks();
  vi.unstubAllGlobals();
});

test("nothing is asked while nobody closes Playprint", async () => {
  await draw();
  await act(() => emit("overview-changed"));
  await settle();
  expect(box()).toBeNull();
});

test("keeping Playprint open has the focus, and its words are read with the question", async () => {
  await draw();
  document.querySelector<HTMLElement>("#page")?.focus();
  await ask(8_040_000);
  expect(document.activeElement?.id).toBe("keep-open");
  const described = document.getElementById(box()?.getAttribute("aria-describedby") ?? "");
  expect(described?.textContent).toContain("2\u00a0h 14\u00a0min de jeu");
  expect(document.getElementById(box()?.getAttribute("aria-labelledby") ?? "")?.textContent).toBe(
    "Des heures de jeu ne sont pas enregistrées",
  );
  await click("#keep-open");
  expect(asked).toEqual(["keep_open"]);
  expect(box()).toBeNull();
  expect(document.activeElement?.id).toBe("page");
});

test("Escape keeps it open, and so does Enter after a click beside the buttons", async () => {
  await draw();
  await ask(60_000);
  await press("Escape");
  expect(box()).toBeNull();
  await ask(60_000);
  (document.activeElement as HTMLElement).blur();
  await press("Enter");
  expect(box()).toBeNull();
  expect(asked).toEqual(["keep_open", "keep_open"]);
});

test("only its own button quits", async () => {
  await draw();
  await ask(60_000);
  await holdOver();
  await click("#quit-anyway");
  expect(asked).toEqual(["quit_anyway"]);
});

test.each([
  [119_000, "1 min 59 s", 119_000],
  [119_900, "1 min 59 s", 119_000],
  [3_659_000, "1 h 59 s", 3_659_000],
  [400, "1 s", 1_000],
])("for %i ms, what is accepted is what is read: %s", async (lostMs, read, accepted) => {
  await draw();
  await ask(lostMs);
  await holdOver();
  expect(box()?.querySelector("strong")?.textContent?.replaceAll("\u00a0", " ")).toBe(read);
  await click("#quit-anyway");
  expect(shown).toEqual([accepted]);
});

test("a new refusal takes the focus back, and no key that is held accepts it", async () => {
  await draw();
  await ask(0);
  await holdOver();
  await press("Tab");
  expect(document.activeElement?.id).toBe("quit-anyway");
  onQuit = () => {
    question = { number: 2, lostMs: 12_000 };
    return emit("closing-changed");
  };
  await press("Enter");
  expect(shown).toEqual([0]);
  expect(document.activeElement?.id).toBe("keep-open");
  // Still held: neither button takes it, before or after the delay.
  await press("Enter", true);
  await holdOver();
  await press("Enter", true);
  document.querySelector<HTMLElement>("#quit-anyway")?.focus();
  await press("Enter", true);
  expect(asked).toEqual(["quit_anyway"]);
  // A fresh press on that button is a choice.
  await press("Enter");
  expect(shown).toEqual([0, 12_000]);
  expect(numbers).toEqual([1, 2]);
});

test("a loss that comes back by itself, or is much larger, is a new question", async () => {
  await draw();
  for (const [before, after] of [
    [0, 12_000],
    [12_000, 7_200_000],
  ] as const) {
    await ask(before);
    await holdOver();
    document.querySelector<HTMLElement>("#quit-anyway")?.focus();
    await ask(after);
    expect(document.activeElement?.id).toBe("keep-open");
    await click("#quit-anyway");
    expect(asked).toEqual([]);
  }
  // The session that goes on is not.
  await holdOver();
  document.querySelector<HTMLElement>("#quit-anyway")?.focus();
  await ask(7_202_000);
  expect(document.activeElement?.id).toBe("quit-anyway");
});

test("a press that began before the refusal is not an answer to it", async () => {
  await draw();
  await ask(0);
  await holdOver();
  const button = document.querySelector<HTMLElement>("#quit-anyway");
  await act(async () => button?.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true })));
  await ask(12_000, 2);
  await holdOver();
  await click("#quit-anyway");
  expect(asked).toEqual([]);
  await click("#quit-anyway");
  expect(shown).toEqual([12_000]);
});

test("quitting after the good news accepts no loss, and a new refusal asks again", async () => {
  await draw();
  await ask(0);
  await holdOver();
  onQuit = () => {
    question = { number: 2, lostMs: 12_000 };
    return emit("closing-changed");
  };
  await click("#quit-anyway");
  expect(shown).toEqual([0]);
  expect(box()?.textContent).toMatch(/12\u00a0s de jeu.*perdu.*Quitter quand même/);
  expect(box()?.querySelector('[role="status"]')?.textContent).toContain("12\u00a0s");
  // The button just changed its meaning: the end of a double click accepts nothing.
  await click("#quit-anyway");
  expect(shown).toEqual([0]);
});

test("the last try is said, happens once, and can be given up", async () => {
  await draw();
  await ask(60_000);
  await holdOver();
  let end: () => void = () => undefined;
  onQuit = () => new Promise<void>((done) => (end = done));
  await click("#quit-anyway");
  await click("#quit-anyway");
  expect(shown).toHaveLength(1);
  expect(box()?.textContent).toContain("Dernier essai");
  await press("Escape");
  expect(asked).toEqual(["quit_anyway", "keep_open"]);
  end();
  await settle();
  expect(box()).toBeNull();
  await ask(60_000);
  expect(box()?.textContent).not.toContain("Dernier essai");
});

test("once all is written, it stops announcing a loss", async () => {
  await draw();
  await ask(60_000);
  question = { number: 1, lostMs: 0 };
  await act(() => emit("overview-changed"));
  await settle();
  expect(box()?.textContent).not.toMatch(/perdu|quand même/);
  expect(box()?.querySelector('[role="status"]')?.textContent).toContain("enregistrées");
  expect(document.activeElement?.id).toBe("keep-open");
});

test("over another question, the keys are for this one only", async () => {
  await draw(true);
  expect(document.activeElement?.id).toBe("other");
  await ask(60_000);
  expect(document.activeElement?.id).toBe("keep-open");
  await press("Tab");
  expect(document.activeElement?.id).toBe("quit-anyway");
  await press("Escape");
  expect(closeOther).not.toHaveBeenCalled();
  expect(box()).toBeNull();
  // The other one takes them again.
  expect(document.activeElement?.id).toBe("other");
  await press("Escape");
  expect(closeOther).toHaveBeenCalledOnce();
});

test("the other question may leave first", async () => {
  await draw(true);
  await ask(60_000);
  await draw(false);
  expect(document.activeElement?.id).toBe("keep-open");
});
