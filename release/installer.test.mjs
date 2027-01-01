/** The steps of `installer/hooks.nsh` that ask Windows something, compiled with
 *  Tauri's own NSIS and run on invented folders and keys. No setup is run: the
 *  program holds these steps only, and shows no window. Skipped where Tauri has not
 *  brought NSIS yet, which it does with the first setup. */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { compile as compiled, makensis, plugins, run } from "./nsis.mjs";

const KEY = `Software\\playprint-probe-${process.pid}`;
/** As `Get-MarkText` writes it, in scripts/pass/place.ps1. */
const MARK = "passage-de-test.txt";
const marked = "playprint-pass\r\nC:\\essai\r\nC:\\essai\r\n";
const TEST = { product: "Playprint Test", program: "playprint-test.exe" };
const REAL = { product: "Playprint", program: "playprint.exe" };

describe.skipIf(!makensis || !plugins)("on this Windows", () => {
  let folder;
  let count = 0;

  const compile = ({ product, program }) => {
    const out = join(folder, `${product}.exe`);
    const refused = compiled(resolve("release/probe.nsi"), {
      OUT: out,
      PLUGINS: plugins,
      HOOKS: resolve("src-tauri/installer/hooks.nsh"),
      PRODUCTNAME: product,
      MAINBINARYNAME: program.replace(".exe", ""),
      WINDOWSUNINSTKEY: KEY,
    });
    expect(refused).toBeNull();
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
  /** NSIS reads its folder without quotes, last. `pass` is the folder that a pass gives
   *  to its setups: this very one, unless a test says another, or null for none. */
  const begin = ({ product }, place, options, pass = place) => {
    const env = { ...process.env, PLAYPRINT_TEST_FOLDER: pass };
    if (pass === null) delete env.PLAYPRINT_TEST_FOLDER;
    const line = `"${join(folder, `${product}.exe`)}" ${options.join(" ")} /D=${place}`;
    return spawnSync(line, { shell: true, windowsHide: true, env }).status;
  };
  const start = (own, place, ...options) => begin(own, place, options);

  beforeAll(() => {
    folder = mkdtempSync(join(tmpdir(), "playprint-probe-"));
    writeFileSync(join(folder, MARK), marked);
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

  describe("a test setup only writes in the folder of its pass", () => {
    const elsewhere = (name, mark) => {
      const pass = join(folder, name);
      mkdirSync(join(pass, "programme"), { recursive: true });
      if (mark !== undefined) writeFileSync(join(pass, MARK), mark);
      return join(pass, "programme");
    };
    /** Nothing written: neither there nor in the folder that was given. */
    const refused = (why, place, options, pass) => {
      expect(begin(TEST, place, options, pass), `${why}: it was not refused`).toBe(4);
      for (const one of [place, pass]) {
        if (one && existsSync(one)) expect(readdirSync(one), `${why}: it wrote in ${one}`).toEqual([]);
      }
    };

    test("another folder, typed and confirmed between two looks of the script", () => {
      // The first page was right: the folder only changes right before the sections.
      const typed = join(folder, "ailleurs");
      for (const mode of [[], ["/UPDATE"]]) refused("typed", holding(), [...mode, `/TYPED=${typed}`]);
      expect(existsSync(typed), "it made the folder that was typed").toBe(false);
      // Even one that is beside, or inside.
      refused("beside", holding(), [`/TYPED=${holding()}`]);
      const inside = holding();
      refused("inside", inside, [`/TYPED=${inside}\\plus`]);
    }, 30_000);

    test("whoever started it is told, and not during an update", () => {
      const hooks = readFileSync("src-tauri/installer/hooks.nsh", "utf8");
      const limit = hooks.split("!macro REFUSE_OUTSIDE_PASS")[1].split("!macroend")[0];
      expect(limit, "the refusal is silent").toMatch(/\{If\} \$WaitedBy == ""\s+MessageBox .*\/SD IDOK/);
    });

    test("the same for the second installation, over the first one", () => {
      const first = holding();
      expect(begin(TEST, first, [])).toBe(0);
      const typed = holding();
      expect(begin(TEST, first, [`/TYPED=${typed}`]), "the second one is not looked at").toBe(4);
      expect(readdirSync(typed)).toEqual([]);
    });

    test("no pass, or one that cannot be read", () => {
      refused("no pass", holding(), [], null);
      refused("an empty folder", holding(), [], "");
      refused("another folder", holding(), [], holding());
      for (const [why, mark] of [["no mark", undefined], ["an empty mark", ""], ["another mark", "autre\r\n"]]) {
        const place = elsewhere(why, mark);
        refused(why, place, [], place);
      }
      // A mark that is not a file.
      const place = elsewhere("dossier", undefined);
      mkdirSync(join(folder, "dossier", MARK));
      refused("a mark that is a folder", place, [], place);
    }, 30_000);

    test("before the first page too, and for an update that Playprint starts", () => {
      const waits = "/WAITED=1 /DECISION=2 /ENDING=3";
      expect(begin(TEST, holding(), ["/WINDOW"]), "in its pass").toBe(42);
      expect(begin(TEST, holding(), ["/WINDOW"], null), "the first page would open").toBe(4);
      refused("an update", holding(), ["/UPDATE", waits], null);
    });

    test("the folder of the pass is accepted", () => {
      for (const mode of [[], ["/UPDATE"]]) {
        const place = holding();
        expect(begin(TEST, place, mode)).toBe(0);
        expect(readdirSync(place)).toContain("written.txt");
      }
    });

    test("the real one goes where the player wants, whatever a pass says", () => {
      for (const pass of [null, "", holding()]) {
        const place = holding();
        expect(begin(REAL, place, [], pass)).toBe(0);
        const typed = holding();
        expect(begin(REAL, place, [`/TYPED=${typed}`], pass)).toBe(0);
        expect(readdirSync(typed)).toContain("written.txt");
      }
    }, 30_000);
  });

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
