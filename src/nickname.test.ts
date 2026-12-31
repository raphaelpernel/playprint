import { expect, test } from "vitest";
import { initialOf, lengthOf, LONGEST } from "./nickname";

test("a nickname is counted the way it is seen", () => {
  expect(lengthOf("Zoé")).toBe(3);
  expect(lengthOf("Zoe\u0301")).toBe(3);
  expect(lengthOf("👨‍👩‍👧‍👦🇫🇷")).toBe(2);
  expect(lengthOf("   ")).toBe(0);
  expect(lengthOf("é".repeat(31))).toBeGreaterThan(LONGEST);
});

test("the initial is the first thing seen, whatever the script", () => {
  expect(initialOf(" zoé")).toBe("Z");
  expect(initialOf("e\u0301mile")).toBe("E\u0301");
  expect(initialOf("👨‍👩‍👧‍👦 famille")).toBe("👨‍👩‍👧‍👦");
  expect(initialOf("زهرة")).toBe("ز");
  expect(initialOf("名前")).toBe("名");
  expect(initialOf("")).toBe("");
});
