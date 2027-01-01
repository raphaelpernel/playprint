/** The NSIS that Tauri brought with its first setup, to compile our own steps and read
 *  what they become. What is compiled here never installs anything. */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";

const tools = join(process.env.LOCALAPPDATA ?? "", "tauri");
const found = (folder, start, end) =>
  (existsSync(folder) ? readdirSync(folder) : [])
    .filter((name) => name.startsWith(start))
    .map((name) => join(folder, name, end))
    .find(existsSync);

export const makensis = found(tools, "NSIS", "makensis.exe");
export const plugins = found(join(tools, "NSIS-plugins"), "", join("Plugins", "x86-unicode"));
/** The dialogs that Modern UI starts from. */
export const dialogs = makensis && join(makensis, "..", "Contrib", "UIs");

export const run = (file, ...options) => spawnSync(file, options, { encoding: "utf8", windowsHide: true });

/** For the programs of this test alone. Two of them that start at the same time in the same
 *  folder may choose the same name for their plugins, and one is then without. */
export function ownTemporary(folder) {
  const own = join(folder, "temporaire");
  mkdirSync(own);
  process.env.TEMP = process.env.TMP = own;
}

/** Null, or what the compiler refused. */
export function compile(script, defines) {
  const options = Object.entries(defines).map(([name, value]) => `/D${name}=${value}`);
  const made = run(makensis, "/V2", ...options, script);
  return made.status === 0 ? null : made.stdout + made.stderr;
}
