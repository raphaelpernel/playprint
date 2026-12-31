/** The server of a try, with invented files. Nothing is installed nor downloaded. */
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, test } from "vitest";
import { setupName } from "./latest.mjs";
import { EARLY, NEW, PRODUCT, serve } from "./try-server.mjs";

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
