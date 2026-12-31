/** A real update with the test identity, for a try by hand. It is installed beside
 *  the real Playprint, with its own data, and only knows this PC.
 *
 *  node release/try.mjs build           two test setups, 9.0.0 then 9.1.0
 *  node release/try.mjs serve [how]     what GitHub would answer, until Ctrl+C
 *
 *  `how`: ok (by default), cut, slow, forged, none, broken.
 *  The key is made for this try only: ours never signs a test setup. */
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { makeLatest, setupName } from "./latest.mjs";

const FOLDER = ".validation/update-try";
const PRODUCT = "Playprint Test";
const [OLD, NEW] = ["9.0.0", "9.1.0"];
const PORT = 1431;
const ROOT = `http://127.0.0.1:${PORT}`;
const TAURI = "node_modules/@tauri-apps/cli/tauri.js";
const NOTES = "- Une version inventée pour cet essai\n- Rien d'autre ne change";

const stop = (why) => {
  console.error(why);
  process.exit(1);
};
const at = (name) => join(FOLDER, name);

function build() {
  rmSync(FOLDER, { recursive: true, force: true });
  mkdirSync(FOLDER, { recursive: true });
  // Tauri reads it from another folder: a relative path would not be found.
  const key = resolve(at("try.key"));
  const made = spawnSync(
    process.execPath,
    [TAURI, "signer", "generate", "--ci", "-p", "essai", "-w", key],
    { stdio: "ignore" },
  );
  if (made.status !== 0) stop("The key of the try could not be made.");
  const pubkey = readFileSync(`${key}.pub`, "utf8").trim();
  for (const version of [OLD, NEW]) {
    const own = at(`${version}.json`);
    writeFileSync(
      own,
      JSON.stringify({
        version,
        bundle: { createUpdaterArtifacts: true },
        plugins: { updater: { pubkey } },
      }),
    );
    const built = spawnSync(
      process.execPath,
      [TAURI, "build", "--config", "src-tauri/tauri.test.conf.json", "--config", own],
      {
        stdio: "inherit",
        env: {
          ...process.env,
          TAURI_SIGNING_PRIVATE_KEY: key,
          TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "essai",
        },
      },
    );
    if (built.status !== 0) stop(`The setup of ${version} could not be built.`);
    const name = setupName(PRODUCT, version);
    for (const file of [name, `${name}.sig`]) {
      copyFileSync(join("target/release/bundle/nsis", file), at(file));
    }
  }
  console.log(`Install ${at(setupName(PRODUCT, OLD))}, then: npm run update:serve`);
}

function serve(how) {
  if (!["ok", "cut", "slow", "forged", "none", "broken"].includes(how)) stop(`No such try: ${how}`);
  const name = setupName(PRODUCT, NEW);
  const setup = readFileSync(at(name));
  const latest = makeLatest({
    version: NEW,
    notes: NOTES,
    signature: readFileSync(at(`${name}.sig`), "utf8"),
    url: `${ROOT}/setup.exe`,
    date: new Date().toISOString(),
  });
  if (how === "forged") setup[setup.length >> 1] ^= 1;

  const server = createServer((request, response) => {
    console.log(`${new Date().toLocaleTimeString("fr-FR")} ${request.method} ${request.url}`);
    if (request.url === "/latest.json") {
      if (how === "none") return void response.writeHead(404).end();
      return void response.end(how === "broken" ? "<html>" : JSON.stringify(latest));
    }
    if (request.url !== "/setup.exe") return void response.writeHead(404).end();
    response.writeHead(200, { "Content-Length": setup.length });
    if (how === "ok" || how === "forged") return void response.end(setup);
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
  // This PC only: nothing on the network can reach it.
  server.listen(PORT, "127.0.0.1", () => console.log(`${ROOT}/latest.json: ${how}`));
}

const [what, how = "ok"] = process.argv.slice(2);
if (what === "build") build();
else if (what === "serve") serve(how);
else stop("build, or serve [ok, cut, slow, forged, none, broken]");
