import { expect, test } from "vitest";
import online from "../../crates/playprint-core/src/covers/online.rs?raw";
import winhttp from "../../crates/playprint-core/src/covers/winhttp.rs?raw";
import configuration from "../../src-tauri/tauri.conf.json";
import { whatLeaves } from "./leaves";

const said = (download: boolean, updates: boolean) =>
  whatLeaves(download, updates).join(" ");

test("what leaves the PC follows the choices, and names the only places asked", () => {
  expect(said(true, true)).toContain("Steam");
  expect(said(false, true)).not.toContain("Steam");
  expect(said(false, true)).toContain("Au démarrage, puis une fois par jour");
  expect(said(false, false)).not.toContain("une fois par jour");
  expect(said(false, false)).toContain("que si tu cliques sur «\u00a0Vérifier maintenant\u00a0»");
  for (const updates of [true, false]) {
    expect(said(true, updates)).toContain("que si tu cliques sur «\u00a0Mettre à jour\u00a0»");
  }
  // Another address in the code would make the sentences false.
  const code = `${online.split("#[cfg(test)]")[0]}${winhttp}`;
  const hosts = [...code.matchAll(/https:\/\/([\w.-]+)/g)].map(([, host]) => host);
  expect([...new Set(hosts)].sort()).toEqual([
    "shared.steamstatic.com",
    "store.steampowered.com",
  ]);
  expect(configuration.plugins.updater.endpoints).toEqual([
    "https://github.com/raphaelpernel/playprint/releases/latest/download/latest.json",
  ]);
});
