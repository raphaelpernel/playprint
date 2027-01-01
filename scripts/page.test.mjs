import { execFile } from "node:child_process";
import { createServer as createWeb } from "node:http";
import { createServer } from "node:net";
import { expect, test } from "vitest";

function ask(port, more) {
  return new Promise((done) => {
    execFile(
      process.execPath,
      ["scripts/page.mjs", String(port), "eval", "1"],
      { env: { ...process.env, PLAYPRINT_PAGE_PATIENCE_MS: "700", ...more } },
      (error, text) => done({ code: error?.code, text }),
    );
  });
}

// A page that stopped answering once held a whole validation until its limit.
test("a page that never answers is reported, not waited for", async () => {
  const silent = createServer((socket) => socket.on("error", () => {}));
  await new Promise((done) => silent.listen(0, "127.0.0.1", done));
  const said = await ask(silent.address().port);
  silent.close();
  expect(said.code).toBe(3);
  expect(said.text).toContain("port: no answer");
}, 15_000);

// Something else may listen there: only the page of the app is driven, and only here.
test("only the expected page of this PC is driven", async () => {
  const app = "http://tauri.localhost/";
  const preview = "http://localhost:1431/preview.html";
  /** One place that offers this page: whether it was driven, and how it ended. */
  const drive = async ({ url, socket = "ws://127.0.0.1:PORT/page", redirect = false, more }) => {
    let driven = false;
    const web = createWeb((request, response) => {
      if (redirect && request.url === "/json") return response.writeHead(302, { location: "/other" }).end();
      const webSocketDebuggerUrl = socket.replace("PORT", web.address().port);
      response.end(JSON.stringify([{ type: "page", url, webSocketDebuggerUrl }]));
    });
    web.on("upgrade", (_, one) => {
      driven = true;
      one.destroy();
    });
    await new Promise((done) => web.listen(0, "127.0.0.1", done));
    await ask(web.address().port, more);
    web.close();
    return driven;
  };
  const refused = {
    "another page": { url: "https://example.com/" },
    "a look-alike": { url: "http://tauri.localhost.example.com/" },
    "another host": { url: app, socket: "ws://localhost:PORT/page" },
    "another protocol": { url: app, socket: "wss://127.0.0.1:PORT/page" },
    "a redirection": { url: app, redirect: true },
    "the preview, without a rehearsal": { url: preview },
  };
  const accepted = {
    "the app": { url: app },
    "the preview": { url: preview, more: { PLAYPRINT_PAGE_ORIGIN: "http://localhost:1431" } },
  };
  const wrong = await Promise.all(
    [...Object.entries(refused), ...Object.entries(accepted)].map(async ([name, one]) =>
      (await drive(one)) === name in accepted ? null : name,
    ),
  );
  expect(wrong.filter(Boolean)).toEqual([]);
}, 30_000);
