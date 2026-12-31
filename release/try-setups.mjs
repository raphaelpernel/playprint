/** What ties the setups of a try to their sources: the pass runs nothing else. */
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Read by `Get-SourceRefusal`, in `scripts/pass/place.ps1`. */
export const SEAL = "essai.json";

/** The commit, and the SHA-256 of every file that is there now. The key of the try
 *  and the configurations are not part of it. */
export function sealTry(folder, commit) {
  const files = {};
  for (const name of readdirSync(folder).sort()) {
    if (!/\.(exe|sig|nsi)$/.test(name)) continue;
    files[name] = createHash("sha256").update(readFileSync(join(folder, name))).digest("hex");
  }
  writeFileSync(join(folder, SEAL), `${JSON.stringify({ commit, files }, null, 2)}\n`);
}

/** What is wrong in the script that Tauri generated for this setup. */
export function scriptProblems(script, version) {
  const said = (name) => new RegExp(`^!define ${name} "(.*)"\\r?$`, "m").exec(script)?.[1];
  const wanted = { VERSION: version, PRODUCTNAME: "Playprint Test", INSTALLWEBVIEW2MODE: "" };
  return Object.entries(wanted)
    .filter(([name, value]) => said(name) !== value)
    .map(([name]) => `The generated script has another ${name}: ${said(name)}`);
}
