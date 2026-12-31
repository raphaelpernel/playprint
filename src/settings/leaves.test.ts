import { expect, test } from "vitest";
import online from "../../crates/playprint-core/src/covers/online.rs?raw";
import winhttp from "../../crates/playprint-core/src/covers/winhttp.rs?raw";
import { whatLeaves } from "./leaves";

test("what leaves the PC follows the choice, and names the only place asked", () => {
  expect(whatLeaves(true)).toContain("Steam");
  expect(whatLeaves(false)).toContain("n’envoie rien");
  expect(whatLeaves(false)).not.toContain("Steam");
  // Another address in the code would make the sentence false.
  const code = `${online.split("#[cfg(test)]")[0]}${winhttp}`;
  const hosts = [...code.matchAll(/https:\/\/([\w.-]+)/g)].map(([, host]) => host);
  expect([...new Set(hosts)].sort()).toEqual([
    "shared.steamstatic.com",
    "store.steampowered.com",
  ]);
});
