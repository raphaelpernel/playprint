/** The server of a try, with invented files. Nothing is installed nor downloaded. */
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, test } from "vitest";
import { setupName } from "./latest.mjs";
import { EARLY, NEW, PRODUCT, serve } from "./try-server.mjs";
import { SEAL, scriptProblems, sealTry } from "./try-setups.mjs";

const SETUP = "MZ une version inventée";
let folder;
beforeAll(() => {
  folder = mkdtempSync(join(tmpdir(), "playprint-try-"));
  for (const [name, content] of [
    [setupName(PRODUCT, NEW), SETUP],
    [EARLY, "MZ une fin immédiate"],
  ]) {
    writeFileSync(join(folder, name), content);
    writeFileSync(join(folder, `${name}.sig`), `signature de ${name}`);
  }
});
afterAll(() => rmSync(folder, { recursive: true, force: true }));

async function asked(how) {
  const lines = [];
  const server = await serve(folder, how, { port: 0, said: (line) => lines.push(line) });
  try {
    const { address, port } = server.address();
    expect(address).toBe("127.0.0.1");
    const latest = await fetch(`http://127.0.0.1:${port}/latest.json`);
    if (!latest.ok) return { status: latest.status };
    const text = await latest.text();
    if (!text.startsWith("{")) return { text };
    const [{ url, signature }] = Object.values(JSON.parse(text).platforms);
    const setup = await (await fetch(url)).text();
    return { version: JSON.parse(text).version, signature, setup, lines };
  } finally {
    server.closeAllConnections();
    await new Promise((done) => server.close(done));
  }
}

test("each way gives what the pass expects", async () => {
  const good = await asked("ok");
  expect(good.version).toBe("9.1.0");
  expect(good.setup).toBe(SETUP);
  expect(good.lines).toEqual(["GET /latest.json", "GET /setup.exe"]);
  // The same signature, for a file that changed.
  const forged = await asked("forged");
  expect(forged.signature).toBe(good.signature);
  expect(forged.setup).not.toBe(SETUP);
  expect(forged.setup.length).toBeGreaterThan(0);
  // Another program, with its own.
  const early = await asked("early");
  expect(early.setup).toBe("MZ une fin immédiate");
  expect(early.signature).toContain(EARLY);
  expect((await asked("none")).status).toBe(404);
  expect((await asked("broken")).text).toBe("<html>");
});

test("the seal holds the commit and the content of each file, and never the key", () => {
  writeFileSync(join(folder, "9.1.0.nsi"), "un script");
  writeFileSync(join(folder, "try.key"), "une clé");
  sealTry(folder, "a".repeat(40));
  const { commit, files } = JSON.parse(readFileSync(join(folder, SEAL), "utf8"));
  expect(commit).toBe("a".repeat(40));
  const name = setupName(PRODUCT, NEW);
  expect(Object.keys(files).sort()).toEqual(
    ["9.1.0.nsi", EARLY, `${EARLY}.sig`, name, `${name}.sig`].sort(),
  );
  expect(files[name]).toBe(createHash("sha256").update(SETUP).digest("hex"));
});

test("a setup that would install WebView, or of another version, is not kept", () => {
  const script = (version, mode) =>
    `!define PRODUCTNAME "Playprint Test"\r\n!define VERSION "${version}"\r\n!define INSTALLWEBVIEW2MODE "${mode}"\r\n`;
  expect(scriptProblems(script("9.1.0", ""), "9.1.0")).toEqual([]);
  expect(scriptProblems(script("9.1.0", "downloadBootstrapper"), "9.1.0")).toHaveLength(1);
  expect(scriptProblems(script("9.0.0", ""), "9.1.0")).toHaveLength(1);
  expect(scriptProblems("", "9.1.0")).toHaveLength(3);
});

test("the test identity never brings WebView with it", () => {
  const read = (name) => JSON.parse(readFileSync(`src-tauri/${name}`, "utf8")).bundle.windows;
  // `silent` is taken away: Tauri refuses it beside `skip`.
  expect(read("tauri.test.conf.json").webviewInstallMode).toEqual({ type: "skip", silent: null });
  expect(read("tauri.conf.json").webviewInstallMode.type).toBe("downloadBootstrapper");
});
