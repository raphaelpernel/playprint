import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { PAUSE_MS, Writing } from "./writing";

const LONG = "x".repeat(31);
const REFUSED = "Les données locales ne sont pas accessibles.";

/** Stands for Rust: the nickname it holds, and whether it can write. */
function open() {
  const rust = { name: "Zoé", broken: false };
  const keep = vi.fn((name: string) => {
    if (rust.broken) return Promise.reject(new Error(REFUSED));
    rust.name = name;
    return Promise.resolve();
  });
  const writing = new Writing(keep);
  return { rust, keep, writing, shown: () => writing.read().draft ?? rust.name };
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());
const pause = () => vi.advanceTimersByTimeAsync(PAUSE_MS);

test("too long, then the focus leaves: the text and its reason stay", async () => {
  const { rust, keep, writing, shown } = open();
  writing.write(LONG);
  await pause();
  await writing.leave();
  expect(shown()).toBe(LONG);
  expect(writing.read().error).toContain("30 caractères au maximum");
  expect(keep).not.toHaveBeenCalled();
  expect(rust.name).toBe("Zoé");
});

test("corrected, then the focus leaves: saved, without any message", async () => {
  const { rust, writing, shown } = open();
  writing.write(LONG);
  await writing.leave();
  writing.write("Ana");
  expect(writing.read().error).toBe("");
  await writing.leave();
  expect(rust.name).toBe("Ana");
  expect(shown()).toBe("Ana");
  expect(writing.read()).toEqual({ draft: undefined, error: "", saved: true });
});

test("Escape brings the saved nickname back, whatever refused the other", async () => {
  const { rust, writing, shown } = open();
  writing.write(LONG);
  await writing.leave();
  writing.cancel();
  expect(shown()).toBe("Zoé");
  expect(writing.read().error).toBe("");

  rust.broken = true;
  writing.write("Ana");
  await pause();
  expect(writing.read().error).toContain(REFUSED);
  writing.cancel();
  expect(shown()).toBe("Zoé");
  expect(writing.read().error).toBe("");
});

test("Escape before the pause saves nothing", async () => {
  const { keep, writing } = open();
  writing.write("Ana");
  writing.cancel();
  await pause();
  await writing.leave();
  expect(keep).not.toHaveBeenCalled();
});

test("a failure to save keeps the text and its reason, and Enter tries again", async () => {
  const { rust, keep, writing, shown } = open();
  rust.broken = true;
  writing.write("Ana");
  // The focus leaves before the pause: the answer comes after it.
  await writing.leave();
  expect(shown()).toBe("Ana");
  expect(writing.read().error).toContain(REFUSED);
  expect(rust.name).toBe("Zoé");

  // Neither another blur nor leaving the screen saves it behind the player's back.
  rust.broken = false;
  await writing.leave();
  expect(shown()).toBe("Ana");
  expect(keep).toHaveBeenCalledTimes(1);

  writing.enter();
  await writing.leave();
  expect(rust.name).toBe("Ana");
  expect(writing.read().error).toBe("");
});

test("a late failure says nothing about what is written since", async () => {
  const { rust, writing, shown } = open();
  rust.broken = true;
  writing.write("Ana");
  writing.flush();
  rust.broken = false;
  writing.write("Anaïs");
  await vi.advanceTimersByTimeAsync(0);
  expect(writing.read().error).toBe("");
  await writing.leave();
  expect(shown()).toBe("Anaïs");
});
