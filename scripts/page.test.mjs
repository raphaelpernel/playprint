import { execFile } from "node:child_process";
import { createServer } from "node:net";
import { expect, test } from "vitest";

// A page that stopped answering once held a whole validation until its limit.
test("a page that never answers is reported, not waited for", async () => {
  const silent = createServer((socket) => socket.on("error", () => {}));
  await new Promise((done) => silent.listen(0, "127.0.0.1", done));
  const said = await new Promise((done) => {
    execFile(
      process.execPath,
      ["scripts/page.mjs", String(silent.address().port), "eval", "1"],
      { env: { ...process.env, PLAYPRINT_PAGE_PATIENCE_MS: "300" } },
      (error, text) => done({ code: error?.code, text }),
    );
  });
  silent.close();
  expect(said.code).toBe(3);
  expect(said.text).toContain("port: no answer");
}, 15_000);
