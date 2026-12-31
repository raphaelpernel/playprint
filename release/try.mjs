/** A real update with the test identity, for a try by hand. It is installed beside
 *  the real Playprint, with its own data, and only knows this PC.
 *
 *  node release/try.mjs build           two test setups, 9.0.0 then 9.1.0
 *  node release/try.mjs serve [how]     what GitHub would answer, until Ctrl+C
 *
 *  `how`: ok (by default), cut, slow, forged, early (a setup that dies at once),
 *  none, broken.
 *  The key is made for this try only: ours never signs a test setup. */
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { setupName } from "./latest.mjs";
import { scriptProblems, sealTry } from "./try-setups.mjs";
import { EARLY, NEW, OLD, PORT, PRODUCT, WAYS, serve } from "./try-server.mjs";

const FOLDER = ".validation/update-try";
/** Where Tauri writes the script of the setup it makes, over the one before. */
const SCRIPT = "target/release/nsis/x64/installer.nsi";
const TAURI = "node_modules/@tauri-apps/cli/tauri.js";

const stop = (why) => {
  console.error(why);
  process.exit(1);
};
const at = (name) => join(FOLDER, name);

/** Which sources a try is made of: the pass refuses another commit than its own. */
function source() {
  const git = (...what) => spawnSync("git", what, { encoding: "utf8" }).stdout.trim();
  return `${git("rev-parse", "HEAD")}${git("status", "--porcelain") ? " modified" : ""}`;
}

function build() {
  const made = source();
  if (made.includes(" ")) console.warn("Not a clean commit: the pass will refuse these setups.");
  rmSync(FOLDER, { recursive: true, force: true });
  mkdirSync(FOLDER, { recursive: true });
  // Tauri reads it from another folder: a relative path would not be found.
  const key = resolve(at("try.key"));
  const keyed = spawnSync(
    process.execPath,
    [TAURI, "signer", "generate", "--ci", "-p", "essai", "-w", key],
    { stdio: "ignore" },
  );
  if (keyed.status !== 0) stop("The key of the try could not be made.");
  const pubkey = readFileSync(`${key}.pub`, "utf8").trim();
  const signed = {
    ...process.env,
    TAURI_SIGNING_PRIVATE_KEY: key,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "essai",
  };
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
        env: signed,
      },
    );
    if (built.status !== 0) stop(`The setup of ${version} could not be built.`);
    const name = setupName(PRODUCT, version);
    for (const file of [name, `${name}.sig`]) {
      copyFileSync(join("target/release/bundle/nsis", file), at(file));
    }
    // The next version writes over it, and a review needs both.
    const problems = scriptProblems(readFileSync(SCRIPT, "utf8"), version);
    if (problems.length > 0) stop(problems.join("\n"));
    copyFileSync(SCRIPT, at(`${version}.nsi`));
  }
  const early = spawnSync("cargo", ["build", "--release", "-p", "playprint-test-window"], {
    stdio: "inherit",
  });
  if (early.status !== 0) stop("The setup that dies could not be built.");
  copyFileSync("target/release/playprint-test-early.exe", at(EARLY));
  // The key goes by the environment, and nothing of it is shown.
  const { TAURI_SIGNING_PRIVATE_KEY: path, ...others } = signed;
  const sealed = spawnSync(process.execPath, [TAURI, "signer", "sign", "--app-version", NEW, at(EARLY)], {
    stdio: "ignore",
    env: { ...others, TAURI_SIGNING_PRIVATE_KEY_PATH: path },
  });
  if (sealed.status !== 0) stop("The setup that dies could not be signed.");
  if (source() !== made) stop("The sources changed during the build: start again.");
  sealTry(FOLDER, made);
  console.log(`Install ${at(setupName(PRODUCT, OLD))}, then: npm run update:serve`);
}

async function start(how) {
  if (!WAYS.includes(how)) stop(`No such try: ${how}`);
  const said = (line) => console.log(`${new Date().toLocaleTimeString("fr-FR")} ${line}`);
  await serve(FOLDER, how, { said });
  console.log(`http://127.0.0.1:${PORT}/latest.json: ${how}`);
}

const [what, how = "ok"] = process.argv.slice(2);
if (what === "build") build();
else if (what === "serve") await start(how);
else stop(`build, or serve [${WAYS.join(", ")}]`);
