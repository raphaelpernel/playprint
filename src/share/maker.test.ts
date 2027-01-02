import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { CardRequest } from "./file";
import { Maker, type Tools } from "./maker";
import { shelf } from "./shelf";

/** Each step waits until the test answers it. */
interface Step {
  name: string;
  image?: number;
  answer: (value?: unknown) => void;
  refuse: (reason: unknown) => void;
}
let steps: Step[];
let cancelled: number[];
let made: CardRequest[];
let maker: Maker;

const step = <T>(name: string, image?: number) =>
  new Promise<T>((resolve, reject) => {
    steps.push({
      name,
      ...(image !== undefined && { image }),
      answer: (value) => resolve(value as T),
      refuse: reject,
    });
  });
const tools: Tools = {
  file: (request) => {
    made.push(request);
    return step("file");
  },
  copy: (image) => step("copy", image),
  place: (name) => step(`place ${name}`),
  save: (image, path) => step(`save ${path}`, image),
  cancel: async (image) => cancelled.push(image),
};
const settle = () => new Promise((done) => setTimeout(done, 0));
const now = () => maker.read().now;
const names = () => steps.map(({ name }) => name);
const at = (place: number) => {
  const one = steps[place];
  if (!one) throw new Error(`Only ${names().join(", ")}`);
  return one;
};
const card = () => ({}) as CardRequest;
const PNG = new Uint8Array(1);

beforeEach(() => {
  steps = [];
  cancelled = [];
  made = [];
  maker = new Maker(tools);
});

afterEach(() => vi.useRealTimers());

test("one image at a time, and what became of it goes with the card", async () => {
  maker.follow(card());
  maker.copy();
  maker.copy();
  void maker.save("a.png");
  expect(now()).toEqual({ kind: "making", what: "copy" });
  at(0).answer(PNG);
  await settle();
  at(1).answer("whole");
  await settle();
  expect(names()).toEqual(["file", "copy"]);
  expect(now()).toEqual({ kind: "copied", partly: false });
  maker.follow(card());
  expect(now()).toEqual({ kind: "idle" });
});

test("a card that changes while it is drawn is never copied", async () => {
  maker.follow(card());
  maker.copy();
  maker.follow(undefined);
  maker.follow(card());
  expect(now()).toEqual({ kind: "changed", what: "copy" });
  at(0).answer(PNG);
  await settle();
  expect(names()).toEqual(["file"]);
  // Rust never heard of it.
  expect(cancelled).toEqual([]);
  expect(now()).toEqual({ kind: "changed", what: "copy" });
});

/** A copy or a save that Rust has, then a card that changes. */
async function dropped(what: "copy" | "save", path = "D:\\a.png") {
  maker.follow(card());
  if (what === "copy") maker.copy();
  else void maker.save("a.png");
  if (what === "save") {
    at(steps.length - 1).answer(path);
    await settle();
  }
  at(steps.length - 1).answer(PNG);
  await settle();
  const sent = at(steps.length - 1);
  maker.follow(undefined);
  maker.follow(card());
  expect(cancelled.at(-1)).toBe(sent.image);
  expect(now()).toEqual({ kind: "stopping", what, asked: true });
  return sent;
}

test.each([
  ["copy", "whole", "dropped"],
  ["save", "D:\\a.png", null],
] as const)("%s: only its real end says whether it left", async (what, done, gone) => {
  const first = await dropped(what);
  maker.follow(card());
  expect(now().kind).toBe("stopping");
  first.answer(gone);
  await settle();
  expect(maker.read()).toEqual({ now: { kind: "changed", what }, left: [] });

  const second = await dropped(what);
  second.answer(done);
  await settle();
  const late = [{ kind: "late", what }];
  expect(maker.read()).toMatchObject({ now: { kind: "idle" }, left: late });
  for (let edit = 0; edit < 3; edit++) maker.follow(card());
  expect(maker.read().left).toMatchObject(late);
  maker.copy();
  expect(maker.read().left).toEqual([]);
});

test("a late copy is said beside the next one, until the clipboard has that one", async () => {
  const old = await dropped("copy");
  maker.copy();
  old.answer("whole");
  await settle();
  const late = [{ kind: "late", what: "copy" }];
  expect(maker.read()).toMatchObject({ now: { kind: "making", what: "copy" }, left: late });
  at(steps.length - 1).answer(PNG);
  await settle();
  expect(at(steps.length - 1).image).toBeGreaterThan(old.image ?? Infinity);
  at(steps.length - 1).answer("whole");
  await settle();
  expect(maker.read()).toEqual({ now: { kind: "copied", partly: false }, left: [] });
});

test("a late save stays said after another copy that ends", async () => {
  const old = await dropped("save");
  maker.copy();
  old.answer("D:\\a.png");
  at(steps.length - 1).answer(PNG);
  await settle();
  at(steps.length - 1).answer("whole");
  await settle();
  expect(maker.read()).toMatchObject({
    now: { kind: "copied", partly: false },
    left: [{ kind: "late", what: "save" }],
  });
});

/** Another save, until Rust has it. */
async function saveTo(path: string) {
  void maker.save("a.png");
  at(steps.length - 1).answer(path);
  await settle();
  at(steps.length - 1).answer(PNG);
  await settle();
  return at(steps.length - 1);
}

test.each([
  ["the old one answers first, same file", "old", "d:\\A.png", 0],
  ["the new one answers first, same file", "new", "d:\\A.png", 0],
  ["the old one answers first, another file", "old", "D:\\b.png", 1],
  ["the new one answers first, another file", "new", "D:\\b.png", 1],
] as const)("two saves: %s", async (_, first, path, warnings) => {
  const old = await dropped("save");
  const next = await saveTo(path);
  const both = [() => old.answer("D:\\a.png"), () => next.answer(path)];
  for (const answer of first === "old" ? both : both.reverse()) {
    answer();
    await settle();
  }
  const { now, left } = maker.read();
  expect(now).toEqual({ kind: "saved", path });
  expect(left).toHaveLength(warnings);
  if (warnings) expect(left[0]).toMatchObject({ kind: "late", path: "D:\\a.png" });
});

test("the old file is still said once another one is saved, not once it is replaced", async () => {
  const old = await dropped("save");
  old.answer("D:\\a.png");
  await settle();
  void maker.save("a.png");
  at(steps.length - 1).answer(null);
  await settle();
  expect(maker.read().left).toHaveLength(1);
  (await saveTo("D:\\b.png")).answer("D:\\b.png");
  await settle();
  expect(maker.read().left).toMatchObject([{ kind: "late", path: "D:\\a.png" }]);
  (await saveTo("D:\\a.png")).answer("D:\\a.png");
  await settle();
  expect(maker.read().left).toEqual([]);
});

test("nothing left is never said while an older image may have, nor once it has", async () => {
  const old = await dropped("copy");
  maker.copy();
  // The second one changes while it is drawn: only the first can have left.
  maker.follow(card());
  expect(now().kind).toBe("stopping");
  old.answer("whole");
  await settle();
  expect(maker.read()).toMatchObject({
    now: { kind: "idle" },
    left: [{ kind: "late", what: "copy" }],
  });
});

const TEN_SECONDS = 10_000;
/** Rust has it, and does not answer. */
async function silent(what: "copy" | "save") {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const soon = () => vi.advanceTimersByTimeAsync(0);
  maker.follow(card());
  if (what === "copy") maker.copy();
  else {
    void maker.save("a.png");
    at(steps.length - 1).answer("D:\\a.png");
    await soon();
  }
  at(steps.length - 1).answer(PNG);
  await soon();
  const sent = at(steps.length - 1);
  await vi.advanceTimersByTimeAsync(TEN_SECONDS - 1);
  expect(now()).toEqual({ kind: "making", what });
  await vi.advanceTimersByTimeAsync(1);
  vi.useRealTimers();
  expect(now()).toEqual({ kind: "unanswered", what, changed: false });
  return sent;
}

test.each([
  ["copy", "whole", { kind: "copied", partly: false }],
  ["save", "D:\\a.png", { kind: "saved", path: "D:\\a.png" }],
] as const)("%s: without an answer, the player acts again and the end is still told", async (what, answer, end) => {
  const slow = await silent(what);
  expect(cancelled).toEqual([]);
  // The window of Windows is closed: still no answer.
  void maker.save("b.png");
  expect(now()).toEqual({ kind: "making", what: "save" });
  at(steps.length - 1).answer(null);
  await settle();
  expect(now()).toEqual({ kind: "unanswered", what, changed: false });
  slow.answer(answer);
  await settle();
  expect(maker.read()).toEqual({ now: end, left: [] });
});

test("a card that changes stops the one without an answer, and nothing is promised", async () => {
  const slow = await silent("copy");
  maker.follow(card());
  expect(cancelled).toEqual([slow.image]);
  expect(now()).toEqual({ kind: "unanswered", what: "copy", changed: true });
  maker.follow(card());
  expect(now().kind).toBe("unanswered");
  slow.answer("whole");
  await settle();
  expect(maker.read()).toMatchObject({
    now: { kind: "idle" },
    left: [{ kind: "late", what: "copy" }],
  });
});

test("a cancelled one that does not answer is said too", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  maker.follow(card());
  maker.copy();
  at(0).answer(PNG);
  await vi.advanceTimersByTimeAsync(0);
  maker.follow(card());
  expect(now().kind).toBe("stopping");
  await vi.advanceTimersByTimeAsync(TEN_SECONDS);
  expect(now()).toEqual({ kind: "unanswered", what: "copy", changed: true });
});

test("an image that is never drawn is given up, as nothing left", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  maker.follow(card());
  maker.copy();
  await vi.advanceTimersByTimeAsync(TEN_SECONDS);
  expect(now().kind).toBe("failed");
  at(0).answer(PNG);
  await vi.advanceTimersByTimeAsync(0);
  expect(names()).toEqual(["file"]);
});

test("a click while the figures come waits for them", async () => {
  maker.follow(card());
  maker.follow(undefined);
  maker.copy();
  expect(names()).toEqual([]);
  const last = card();
  maker.follow(last);
  expect(made).toEqual([last]);
  expect(made[0]).toBe(last);

  maker.leave();
  maker.follow(undefined);
  maker.copy();
  maker.stop();
  expect(now()).toEqual({ kind: "idle" });
  maker.follow(card());
  expect(made).toHaveLength(1);
});

test("saving asks where first, and draws the card of that moment", async () => {
  maker.follow(card());
  void maker.save("a.png");
  const last = card();
  maker.follow(last);
  expect(names()).toEqual(["place a.png"]);
  at(0).answer("D:\\b.png");
  await settle();
  expect(made[0]).toBe(last);
  at(1).answer(PNG);
  await settle();
  at(2).answer("D:\\b.png");
  await settle();
  expect(now()).toEqual({ kind: "saved", path: "D:\\b.png" });
});

test("closing the window without a choice is not an error", async () => {
  maker.follow(card());
  void maker.save("a.png");
  at(0).answer(null);
  await settle();
  expect(now()).toEqual({ kind: "idle" });
  expect(made).toEqual([]);
});

test("a failure says why, and does not prevent another try", async () => {
  maker.follow(card());
  maker.copy();
  at(0).refuse(new Error("Les polices manquent."));
  await settle();
  expect(now()).toEqual({ kind: "failed", reason: "Les polices manquent." });
  void maker.save("a.png");
  at(1).refuse("Refusé.");
  await settle();
  expect(now()).toEqual({ kind: "failed", reason: "Refusé." });
  maker.copy();
  expect(now()).toEqual({ kind: "making", what: "copy" });
});

test("leaving the screen drops the image and forgets what was said", async () => {
  maker.follow(card());
  maker.copy();
  at(0).answer(PNG);
  await settle();
  maker.leave();
  expect(cancelled).toEqual([at(1).image]);
  at(1).answer("whole");
  await settle();
  expect(maker.read()).toEqual({ now: { kind: "idle" }, left: [] });
});

test("a cover that failed on the screen does not come back in the file", async () => {
  let asked = 0;
  const load = shelf(async () => (asked++ === 0 ? null : ({} as never)));
  expect(await load(["a"])).toBeNull();
  expect(await load(["a"])).toBeNull();
  expect(await load(["b"])).not.toBeNull();
});
