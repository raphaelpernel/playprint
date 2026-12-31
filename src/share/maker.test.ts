import { beforeEach, expect, test } from "vitest";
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
  cancel: (image) => cancelled.push(image),
};
const settle = () => new Promise((done) => setTimeout(done, 0));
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

test("one image at a time, and what became of it goes with the card", async () => {
  maker.follow(card());
  maker.copy();
  maker.copy();
  void maker.save("a.png");
  expect(maker.read()).toEqual({ kind: "making", what: "copy" });
  at(0).answer(PNG);
  await settle();
  at(1).answer();
  await settle();
  expect(names()).toEqual(["file", "copy"]);
  expect(maker.read()).toEqual({ kind: "copied" });
  maker.follow(card());
  expect(maker.read()).toEqual({ kind: "idle" });
});

test("a card that changes while it is drawn is never copied", async () => {
  maker.follow(card());
  maker.copy();
  maker.follow(undefined);
  maker.follow(card());
  expect(maker.read()).toEqual({ kind: "changed", what: "copy" });
  at(0).answer(PNG);
  await settle();
  expect(names()).toEqual(["file"]);
  expect(cancelled).toHaveLength(1);
  expect(maker.read()).toEqual({ kind: "changed", what: "copy" });
});

test.each(["copy", "save"] as const)(
  "a card that changes during a %s: Rust is told, and a late success is not hidden",
  async (what) => {
    maker.follow(card());
    if (what === "copy") maker.copy();
    else void maker.save("a.png");
    if (what === "save") {
      at(0).answer("D:\\a.png");
      await settle();
    }
    at(steps.length - 1).answer(PNG);
    await settle();
    const working = at(steps.length - 1);
    maker.follow(undefined);
    expect(cancelled).toEqual([working.image]);
    expect(maker.read()).toEqual({ kind: "changed", what });
    working.answer("D:\\a.png");
    await settle();
    expect(maker.read()).toEqual({ kind: "late", what });
  },
);

test("an image that Rust dropped stays dropped, and the next one has a higher number", async () => {
  maker.follow(card());
  maker.copy();
  at(0).answer(PNG);
  await settle();
  maker.follow(undefined);
  at(1).refuse("La carte a changé.");
  await settle();
  expect(maker.read()).toEqual({ kind: "changed", what: "copy" });
  maker.follow(card());
  maker.copy();
  at(2).answer(PNG);
  await settle();
  expect(at(3).image).toBeGreaterThan(cancelled[0] ?? Infinity);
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

  maker.stop();
  maker.follow(undefined);
  maker.copy();
  maker.stop();
  expect(maker.read()).toEqual({ kind: "idle" });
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
  expect(maker.read()).toEqual({ kind: "saved", path: "D:\\b.png" });
});

test("closing the window without a choice is not an error", async () => {
  maker.follow(card());
  void maker.save("a.png");
  at(0).answer(null);
  await settle();
  expect(maker.read()).toEqual({ kind: "idle" });
  expect(made).toEqual([]);
});

test("a failure says why, and does not prevent another try", async () => {
  maker.follow(card());
  maker.copy();
  at(0).refuse(new Error("Les polices manquent."));
  await settle();
  expect(maker.read()).toEqual({ kind: "failed", reason: "Les polices manquent." });
  void maker.save("a.png");
  at(1).refuse("Refusé.");
  await settle();
  expect(maker.read()).toEqual({ kind: "failed", reason: "Refusé." });
  maker.copy();
  expect(maker.read()).toEqual({ kind: "making", what: "copy" });
});

test("leaving the screen drops the image", async () => {
  maker.follow(card());
  maker.copy();
  at(0).answer(PNG);
  await settle();
  maker.stop();
  expect(cancelled).toEqual([at(1).image]);
});

test("a cover that failed on the screen does not come back in the file", async () => {
  let asked = 0;
  const load = shelf(async () => (asked++ === 0 ? null : ({} as never)));
  expect(await load(["a"])).toBeNull();
  expect(await load(["a"])).toBeNull();
  expect(await load(["b"])).not.toBeNull();
});
