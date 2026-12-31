/** The steps of `installer/hooks.nsh` that ask Windows something, compiled with
 *  Tauri's own NSIS and run on invented folders and keys. No setup is run: the
 *  program holds these steps only, and shows no window. Skipped where Tauri has not
 *  brought NSIS yet, which it does with the first setup. */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, test } from "vitest";

const tools = join(process.env.LOCALAPPDATA ?? "", "tauri");
const found = (start, end) =>
  (existsSync(tools) ? readdirSync(tools) : [])
    .filter((name) => name.startsWith(start))
    .map((name) => join(tools, name, end))
    .find(existsSync);
const makensis = found("NSIS", "makensis.exe");
const plugins = join(tools, "NSIS-plugins");
const plugin =
  existsSync(plugins) &&
  readdirSync(plugins)
    .map((name) => join(plugins, name, "Plugins", "x86-unicode"))
    .find(existsSync);

const KEY = `Software\\playprint-probe-${process.pid}`;
const TEST = { product: "Playprint Test", program: "playprint-test.exe" };
const REAL = { product: "Playprint", program: "playprint.exe" };

describe.skipIf(!makensis || !plugin)("on this Windows", () => {
  let folder;
  let count = 0;

  const run = (file, ...options) => spawnSync(file, options, { encoding: "utf8", windowsHide: true });
  const compile = ({ product, program }) => {
    const out = join(folder, `${product}.exe`);
    const defines = {
      OUT: out,
      PLUGINS: plugin,
      HOOKS: resolve("src-tauri/installer/hooks.nsh"),
      PRODUCTNAME: product,
      MAINBINARYNAME: program.replace(".exe", ""),
      WINDOWSUNINSTKEY: KEY,
    };
    const options = Object.entries(defines).map(([name, value]) => `/D${name}=${value}`);
    const made = run(makensis, "/V2", ...options, resolve("release/probe.nsi"));
    expect(made.status, made.stdout + made.stderr).toBe(0);
  };
  /** A folder that holds these files. */
  const holding = (...files) => {
    const place = join(folder, `lieu ${++count}`);
    mkdirSync(place);
    for (const file of files) writeFileSync(join(place, file), "avant");
    return place;
  };
  const register = (product, place) =>
    run("reg", "add", `HKCU\\${KEY}\\${product}`, "/f", "/v", "UninstallString", "/d", `"${place}\\uninstall.exe"`);
  /** NSIS reads its folder without quotes, last. */
  const start = ({ product }, place, ...options) =>
    spawnSync(`"${join(folder, `${product}.exe`)}" ${options.join(" ")} /D=${place}`, {
      shell: true,
      windowsHide: true,
    }).status;

  beforeAll(() => {
    folder = mkdtempSync(join(tmpdir(), "playprint-probe-"));
    compile(TEST);
    compile(REAL);
  }, 60_000);
  afterAll(() => {
    run("reg", "delete", `HKCU\\${KEY}`, "/f");
    rmSync(folder, { recursive: true, force: true });
  });

  test("neither identity writes in the folder of the other", () => {
    for (const [own, other] of [
      [TEST, REAL],
      [REAL, TEST],
    ]) {
      const refused = (place, ...options) => {
        const before = readdirSync(place);
        expect(start(own, place, ...options), own.product).toBe(4);
        expect(readdirSync(place)).toEqual(before);
      };
      // Its program, even beside ours, in an update too.
      refused(holding(other.program));
      refused(holding(other.program, own.program, "uninstall.exe"));
      refused(holding(other.program, own.program), "/UPDATE", "/WAITED=playprint-personne");
      // Its uninstaller, known by Windows or not.
      refused(holding("uninstall.exe"));
      const taken = holding("uninstall.exe", own.program);
      register(other.product, taken);
      refused(taken);
      // An earlier installation of ours is not enough.
      const mixed = holding("uninstall.exe", other.program);
      register(own.product, mixed);
      refused(mixed);
    }
  }, 60_000);

  test("its own folder is accepted, whole or not", () => {
    for (const own of [TEST, REAL]) {
      const repaired = holding("uninstall.exe");
      register(own.product, repaired);
      for (const place of [holding(), holding("notes.txt"), holding(own.program, "uninstall.exe"), repaired]) {
        expect(start(own, place), own.product).toBe(0);
        expect(readdirSync(place)).toContain("written.txt");
      }
    }
  }, 60_000);

  test("a refused update does not even create the folder", () => {
    const place = join(folder, "nulle part");
    expect(start(TEST, place, "/UPDATE", "/WAITED=1 /DECISION=2 /ENDING=3")).toBe(6);
    expect(existsSync(place)).toBe(false);
  });

  // With a Playprint that waits: src-tauri/src/update/held/tests.rs.
  test("an update that no Playprint waits for touches nothing", () => {
    for (const signals of ["/WAITED=playprint-personne", "/WAITED=1 /DECISION=2 /ENDING=3"]) {
      const alone = holding(TEST.program);
      expect(start(TEST, alone, "/UPDATE", signals)).toBe(5);
      expect(readdirSync(alone)).toEqual([TEST.program]);
    }
  }, 60_000);
});
