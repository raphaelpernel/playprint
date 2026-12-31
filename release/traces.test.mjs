import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { tracesIn, tracesProblems } from "./traces.mjs";
import { unpack } from "./unpack.mjs";

/** Invented bytes, compressed by another program as NSIS does. */
const setup = readFileSync("release/fixtures/invented-setup.bin");
const pc = {
  user: "Zelda",
  profile: "C:\\Users\\Zelda",
  workspace: "C:\\Users\\Zelda\\Projet",
};

test("a setup is unpacked whole, or refused", () => {
  const content = unpack(setup);
  expect(content.length).toBe(5460);
  expect(createHash("sha256").update(content).digest("hex")).toBe("a6bde15a84852a2520b53a608b2186fccc4f2e974786d55236424cb79df4d47e");
  expect(() => unpack(setup.subarray(0, 600))).toThrow("cut");
  expect(() => unpack(Buffer.from("MZ"))).toThrow("not a setup");
});

test("what tells who built a setup is found inside it, and never repeated", () => {
  // Compressed, nothing shows from the outside.
  expect(tracesIn(setup, pc)).toEqual({ user: 0, profile: 0, workspace: 0 });
  expect(tracesIn(unpack(setup), pc)).toEqual({ user: 2, profile: 2, workspace: 1 });
  const said = tracesProblems(setup, undefined, pc);
  expect(said).toHaveLength(3);
  expect(said.join().toLowerCase()).not.toContain("zelda");
  const other = { user: "Link", profile: "C:\\Users\\Link", workspace: "D:\\Projet" };
  expect(tracesProblems(setup, undefined, other)).toEqual([]);
});

test("every way to write a folder counts, and a longer word does not", () => {
  const count = (text, encoding = "utf8") => tracesIn(Buffer.from(text, encoding), pc);
  const all = { user: 1, profile: 1, workspace: 1 };
  for (const path of [
    "c:\\users\\ZELDA\\projet\\x",
    "C:/Users/Zelda/Projet/x",
    "C:\\\\Users\\\\Zelda\\\\Projet",
  ]) {
    expect(count(path), path).toEqual(all);
    expect(count(path, "utf16le"), path).toEqual(all);
    expect(count(`!${path}`, "utf8"), path).toEqual(all);
    const odd = Buffer.concat([Buffer.from("!"), Buffer.from(path, "utf16le")]);
    expect(tracesIn(odd, pc), path).toEqual(all);
  }
  expect(count("/home/zelda/x")).toEqual({ user: 1, profile: 0, workspace: 0 });
  // The address of a repository may start with the same letters.
  expect(count("https://github.com/zeldapernel/x").user).toBe(0);
  const accent = { ...pc, user: "Zoé" };
  for (const encoding of ["utf8", "latin1", "utf16le"]) {
    expect(tracesIn(Buffer.from("\\Zoé\\", encoding), accent).user, encoding).toBe(1);
  }
});
