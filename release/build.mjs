/** Builds the signed setup of a release and its `latest.json`. Publishes nothing.
 *
 *  node release/build.mjs <file of notes>            builds, then checks
 *  node release/build.mjs <file of notes> --no-build only checks what was built
 *
 *  PLAYPRINT_SECRETS: the project's secrets folder. The key is given to the build
 *  by its path, for that command alone; nothing here ever writes it. */
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { makeLatest, problemsOf, setupAddress, setupName } from "./latest.mjs";
import { tracesProblems } from "./traces.mjs";
import { unpack } from "./unpack.mjs";

const TARGET = "target/release";
const OUT = "target/release/publish";
/** The address of the tests: never in the real program. */
const LOCAL = "127.0.0.1:1431";

const stop = (why) => {
  console.error(why);
  process.exit(1);
};
const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));

const [notesFile, option] = process.argv.slice(2);
if (!notesFile) stop("Which file holds the notes of this version?");
const notes = readFileSync(notesFile, "utf8");
const { productName, plugins } = readJson("src-tauri/tauri.conf.json");
const { version } = readJson("package.json");
// The setup takes its version from Cargo, the page and this file from npm.
if (!readFileSync("Cargo.toml", "utf8").includes(`\nversion = "${version}"`)) {
  stop(`Cargo.toml and package.json do not have the same version (${version}).`);
}
const setup = join(TARGET, "bundle/nsis", setupName(productName, version));

if (option !== "--no-build") {
  const secrets = process.env.PLAYPRINT_SECRETS;
  if (!secrets) stop("PLAYPRINT_SECRETS must be the project's secrets folder.");
  // Tauri reads it from another folder: a relative path would not be found.
  const key = resolve(secrets, "playprint.key");
  for (const file of [key, join(secrets, "mot-de-passe.txt")]) {
    if (!statSync(file, { throwIfNoEntry: false })?.size) stop("The signing key is not there.");
  }
  // An older setup must not pass for this one.
  for (const old of [setup, `${setup}.sig`]) rmSync(old, { force: true });
  const built = spawnSync(
    process.execPath,
    [
      "node_modules/@tauri-apps/cli/tauri.js",
      ...["build", "--config", "src-tauri/tauri.release.conf.json"],
    ],
    {
      stdio: "inherit",
      env: {
        ...process.env,
        TAURI_SIGNING_PRIVATE_KEY: key,
        TAURI_SIGNING_PRIVATE_KEY_PASSWORD: readFileSync(
          join(secrets, "mot-de-passe.txt"),
          "utf8",
        ).trim(),
      },
    },
  );
  if (built.status !== 0) stop("The build failed.");
}

const url = setupAddress(version);
const latest = makeLatest({
  version,
  notes,
  signature: readFileSync(`${setup}.sig`, "utf8"),
  url,
  date: new Date().toISOString(),
});
const bytes = readFileSync(setup);
const problems = problemsOf({
  latest,
  setup: bytes,
  version,
  publicKey: plugins.updater.pubkey,
  url,
});
// What players get, and not what is left beside it on this PC.
const content = unpack(bytes);
if (!content.includes(plugins.updater.endpoints[0])) {
  problems.push("The program does not hold the address of the releases.");
}
if (content.includes(LOCAL)) problems.push("The program holds the address of the tests.");
problems.push(...tracesProblems(bytes, content));
if (problems.length > 0) stop(`Do not publish:\n- ${problems.join("\n- ")}`);

rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });
copyFileSync(setup, join(OUT, setupName(productName, version)));
writeFileSync(join(OUT, "latest.json"), `${JSON.stringify(latest, null, 2)}\n`);
console.log(`Playprint ${version}: signed, checked, ready in ${OUT}.`);
console.log(`Both files go to the release v${version}.`);
