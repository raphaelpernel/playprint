/** What GitHub would answer during a try of an update: this PC only. */
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { makeLatest, setupName } from "./latest.mjs";

export const PRODUCT = "Playprint Test";
export const [OLD, NEW] = ["9.0.0", "9.1.0"];
/** The address that `tauri.test.conf.json` knows. */
export const PORT = 1431;
/** Signed as the new version is, it ends before it does anything. */
export const EARLY = `${PRODUCT}_${NEW}_early.exe`;
export const WAYS = ["ok", "cut", "slow", "forged", "early", "none", "broken"];
const NOTES = "- Une version inventée pour cet essai\n- Rien d'autre ne change";

export function serve(folder, how, { port = PORT, said = () => undefined } = {}) {
  const name = how === "early" ? EARLY : setupName(PRODUCT, NEW);
  const setup = readFileSync(join(folder, name));
  const signature = readFileSync(join(folder, `${name}.sig`), "utf8");
  if (how === "forged") setup[setup.length >> 1] ^= 1;

  const server = createServer((request, response) => {
    said(`${request.method} ${request.url}`);
    if (request.url === "/latest.json") {
      if (how === "none") return void response.writeHead(404).end();
      const latest = makeLatest({
        version: NEW,
        notes: NOTES,
        signature,
        url: `http://127.0.0.1:${server.address().port}/setup.exe`,
        date: new Date().toISOString(),
      });
      return void response.end(how === "broken" ? "<html>" : JSON.stringify(latest));
    }
    if (request.url !== "/setup.exe") return void response.writeHead(404).end();
    response.writeHead(200, { "Content-Length": setup.length });
    if (how !== "slow" && how !== "cut") return void response.end(setup);
    // In a hundred parts, over half a minute: time to look, cancel or open a game.
    const part = Math.ceil(setup.length / 100);
    let sent = 0;
    const next = () => {
      if (response.destroyed) return;
      if (how === "cut" && sent > setup.length / 3) return void response.destroy();
      response.write(setup.subarray(sent, sent + part));
      sent += part;
      if (sent >= setup.length) response.end();
      else setTimeout(next, 300);
    };
    next();
  });
  // Nothing on the network can reach it.
  return new Promise((done, failed) => {
    server.once("error", failed);
    server.listen(port, "127.0.0.1", () => done(server));
  });
}
