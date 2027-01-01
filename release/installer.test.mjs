/** The steps of `installer/hooks.nsh` that ask Windows something, compiled with
 *  Tauri's own NSIS and run on invented folders and keys. No setup is run: the
 *  program holds these steps only, and shows no window. Skipped where Tauri has not
 *  brought NSIS yet, which it does with the first setup. */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { compile as compiled, makensis, ownTemporary, plugins, run } from "./nsis.mjs";

const KEY = `Software\\playprint-probe-${process.pid}`;
/** As `Get-MarkText` writes it, in scripts/pass/place.ps1. */
const MARK = "passage-de-test.txt";
const marked = (pass, place = pass, more = "") => Buffer.from(`\ufeffplayprint-pass\r\n${pass}\r\n${place}\r\n${more}`, "utf16le");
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
    ownTemporary(folder);
    writeFileSync(join(folder, MARK), marked(folder));
    compile(TEST);
    compile(REAL);
  }, 60_000);
  afterAll(() => {
    run("reg", "delete", `HKCU\\${KEY}`, "/f");
    // The last one may still be closing.
    rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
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
      const line = Buffer.from("\ufeffplayprint-pass\r\n", "utf16le");
      const wrong = { "its first line only": line, "another pass": marked("C:\\autre") };
      wrong["another place"] = marked(join(folder, "another place"), "C:\\autre");
      wrong["one line more"] = marked(join(folder, "one line more"), undefined, "autre\r\n");
      for (const [why, mark] of Object.entries(wrong)) {
        const place = elsewhere(why, mark);
        for (const mode of [[], ["/UPDATE"], ["/WINDOW"]]) refused(why, place, mode, place);
      }
      // A mark that is not a file.
      const place = elsewhere("dossier", undefined);
      mkdirSync(join(folder, "dossier", MARK));
      refused("a mark that is a folder", place, [], place);
    }, 30_000);

    test("a folder that is not there, or that leads somewhere else", () => {
      const missing = join(folder, "pas encore");
      const real = holding();
      const link = join(folder, "lien");
      symlinkSync(real, link, "junction");
      // The folder of the pass itself, with a mark that is right.
      const pass = join(folder, "lien de l'essai");
      const behind = elsewhere("derriere", marked(pass));
      symlinkSync(join(folder, "derriere"), pass, "junction");
      const file = join(folder, "fichier");
      writeFileSync(file, "avant");
      for (const mode of [[], ["/UPDATE"], ["/WINDOW"]]) {
        refused("missing", missing, mode, missing);
        expect(existsSync(missing), "it made the folder").toBe(false);
        refused("a junction", link, mode, link);
        refused("a pass behind a junction", join(pass, "programme"), mode, join(pass, "programme"));
        expect(readdirSync(behind)).toEqual([]);
        expect(begin(TEST, file, mode), "a file").toBe(4);
      }
    }, 60_000);

    test("before the first page too, and for an update that Playprint starts", () => {
      const waits = "/WAITED=1 /DECISION=2 /ENDING=3";
      expect(begin(TEST, holding(), ["/WINDOW"]), "in its pass").toBe(42);
      expect(begin(TEST, holding(), ["/WINDOW"], null), "the first page would open").toBe(4);
      refused("an update", holding(), ["/UPDATE", waits], null);
    });

    test("the folder of the pass is accepted", () => {
      for (const mode of [[], ["/UPDATE"]]) {
        const place = holding();
        // Windows may say more of a folder: this one is left out of the search.
        run("attrib", "+I", place);
        expect(begin(TEST, place, mode)).toBe(0);
        expect(readdirSync(place)).toContain("written.txt");
      }
      // The name of the account may have an accent.
      const pass = join(folder, "élève");
      const place = elsewhere("élève", marked(pass));
      expect(begin(TEST, place, []), "a folder with an accent").toBe(0);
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

  // "Désinstaller avant" runs the uninstaller that is there, then the sections: it would
  // take the key with the mark of the pass, and nothing would clean the next one.
  describe("the uninstaller that the setup starts", () => {
    const keyOf = ({ product }) => `HKCU\\${KEY}\\${product}`;
    const isMarked = (own) => run("reg", "query", keyOf(own), "/v", MARK).status === 0;
    const installed = (own) => {
      const place = holding();
      run("reg", "delete", keyOf(own), "/f");
      run("reg", "add", keyOf(own), "/f", "/v", MARK, "/d", "essai");
      expect(begin(own, place, ["/WHOLE"])).toBe(0);
      expect(readdirSync(place)).toEqual(["uninstall.exe", "written.txt"]);
      return place;
    };

    test("does nothing during a pass: its key stays, and the next choice goes on", () => {
      const place = installed(TEST);
      // 43: back on the page, as after "Annuler" in the uninstaller.
      expect(begin(TEST, place, ["/WHOLE", "/NESTED"]), "the old version was uninstalled").toBe(43);
      expect(readdirSync(place)).toEqual(["uninstall.exe", "written.txt"]);
      expect(isMarked(TEST), "the mark of the pass is lost").toBe(true);
      expect(begin(TEST, place, ["/WHOLE"])).toBe(0);
      expect(isMarked(TEST), "the mark of the pass is lost").toBe(true);
    }, 30_000);

    test("still works when the player opens it", async () => {
      const place = installed(TEST);
      run(join(place, "uninstall.exe"), "/S");
      // It goes on from a copy of itself.
      await expect.poll(() => isMarked(TEST) || existsSync(place), { timeout: 10_000 }).toBe(false);
    }, 30_000);

    test("is free in the real setup", () => {
      const place = installed(REAL);
      expect(begin(REAL, place, ["/WHOLE", "/NESTED"])).toBe(0);
      expect(isMarked(REAL)).toBe(false);
    }, 30_000);
  });

  test("a refused update does not even create the folder", () => {
    const place = join(folder, "nulle part");
    for (const [own, code] of [[TEST, 4], [REAL, 6]]) {
      expect(start(own, place, "/UPDATE", "/WAITED=1 /DECISION=2 /ENDING=3")).toBe(code);
      expect(existsSync(place)).toBe(false);
    }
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
