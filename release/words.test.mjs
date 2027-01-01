/** What the setup says, as the compiled program says it: in French, to a friend, in
 *  boxes where it fits. Nothing is installed and no window opens. Skipped where Tauri
 *  has not brought NSIS yet. */
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, test, vi } from "vitest";
import { compile, dialogs, makensis, ownTemporary, plugins, run } from "./nsis.mjs";
import { formalIn, lookProblems, productOf } from "./look.mjs";
import { unpack } from "./unpack.mjs";
import { SIZES } from "./images.mjs";
import { template, confirmBox } from "./template.mjs";

// Slow rather than stuck when the PC is busy.
vi.setConfig({ testTimeout: 30_000 });

const SCREENS = [96, 120, 144, 168, 192, 240, 288];
/** NSIS's own font: the setup does not choose another one. */
const FONT = { font: "MS Shell Dlg", points: 8 };
const SEGOE = { font: "Segoe UI", points: 9 };
/** The numbers of NSIS's dialogs, and of their parts. */
const [FOLDER, WINDOW, PROGRESS, CONFIRM] = [103, 105, 106, 107];

const KEY = `Software\\playprint-words-${process.pid}`;
const PRODUCT = "Playprint Test";
const words = readFileSync("src-tauri/installer/French.nsh", "utf8");
const names = [...words.matchAll(/^LangString (\S+)/gm)].map(([, name]) => name);

/** Each part of a dialog: its number, then its place in units. */
function partsOf(dialog) {
  const bytes = Buffer.from(dialog, "base64");
  let at = 16;
  const word = () => bytes.readUInt16LE((at += 2) - 2);
  const text = () => {
    const first = word();
    if (first === 0xffff) word();
    else if (first) while (word());
  };
  const count = word();
  at += 8;
  for (const skip of [text, text, text]) skip();
  // Size, weight and name of the font.
  at += 6;
  text();
  const parts = {};
  for (let i = 0; i < count; i++) {
    at = ((at + 3) & ~3) + 12;
    const [x, y, width, height] = [word(), word(), word(), word()];
    parts[bytes.readUInt32LE(at)] = { x, y, width, height };
    at += 4;
    for (const skip of [text, text]) skip();
    at += word();
  }
  return parts;
}

describe.skipIf(!makensis || !plugins)("the words of the setup", () => {
  let folder;
  let parts;
  const program = () => join(folder, "words.exe");
  const build = (out, product) => {
    const list = join(folder, "list.nsh");
    writeFileSync(list, names.map((name) => `FileWriteUTF16LE $1 "${name}$\\t$(${name})$\\n"`).join("\n"));
    // Tauri includes a copy of its own, which it starts with this mark.
    const copy = join(folder, "French.nsh");
    writeFileSync(copy, `\ufeff${words}`);
    const refused = compile(resolve("release/words.nsi"), {
      OUT: out,
      PLUGINS: plugins,
      HOOKS: resolve("src-tauri/installer/hooks.nsh"),
      WORDS: copy,
      LIST: list,
      PRODUCTNAME: product,
      COPYRIGHT: "Playprint",
      MAINBINARYNAME: product === PRODUCT ? "playprint-test" : "playprint",
      VERSION: "9.1.0",
      WINDOWSUNINSTKEY: KEY,
    });
    expect(refused).toBeNull();
  };
  /** What it says with this version already there, or none. */
  const say = (installed, ...options) => {
    run("reg", "delete", `HKCU\\${KEY}`, "/f");
    if (installed !== undefined) {
      run("reg", "add", `HKCU\\${KEY}\\${PRODUCT}`, "/f", "/v", "DisplayVersion", "/d", installed);
    }
    expect(run(program(), ...options).status).toBe(0);
    const said = readFileSync(join(folder, "words.txt"), "utf16le");
    return Object.fromEntries(said.split(/\n(?=[\w^]+\t)/).map((line) => line.replace(/\n$/, "").split("\t")));
  };
  const measure = (asked) => {
    const file = join(folder, "asked.json");
    writeFileSync(file, JSON.stringify(asked));
    const options = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", resolve("release/measure.ps1"), file];
    const made = run("powershell", ...options);
    expect(made.status, made.stderr).toBe(0);
    return JSON.parse(made.stdout);
  };
  /** In pixels, on each screen. */
  const sizes = (text, width = 0, how = FONT, bold = false) =>
    measure({ dialogs: [], texts: SCREENS.map((dpi) => ({ text, width, dpi, bold, ...how })) }).texts.map(
      ([x, y, wide, high], i) => ({ dpi: SCREENS[i], x, y, wide, high }),
    );

  beforeAll(() => {
    folder = mkdtempSync(join(tmpdir(), "playprint-words-"));
    ownTemporary(folder);
    build(program(), PRODUCT);
    writeFileSync(join(folder, "passage-de-test.txt"), `\ufeffplayprint-pass\r\n${folder}\r\n${folder}\r\n`, "utf16le");
    process.env.PLAYPRINT_TEST_FOLDER = join(folder, "programme");
    mkdirSync(process.env.PLAYPRINT_TEST_FOLDER);
    const [ui, right] = ["modern.exe", "modern_headerbmpr.exe"].map((name) => join(dialogs, name));
    const asked = { dialogs: [[ui, FOLDER], [right, WINDOW], [ui, PROGRESS], [ui, CONFIRM]], texts: [] };
    const [folderPage, window, progress, confirm] = measure(asked).dialogs.map(partsOf);
    parts = { folderPage, window, progress, confirm };
  }, 60_000);
  afterAll(() => {
    delete process.env.PLAYPRINT_TEST_FOLDER;
    run("reg", "delete", `HKCU\\${KEY}`, "/f");
    rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
  });

  test("our file has no mark of its own: with two of them, the setup is not built", () => {
    expect(words.charCodeAt(0)).not.toBe(0xfeff);
  });

  test("every sentence is the one of our file, and none says vous", () => {
    const said = say();
    expect(Object.keys(said)).toEqual(["checked", ...names]);
    for (const name of names) expect(said[name], name).toMatch(/\p{L}/u);
    expect(Object.entries(said).filter(([, text]) => formalIn(text))).toEqual([]);
    expect(said.MUI_TEXT_WELCOME_INFO_TITLE).toBe("Installer Playprint Test");
    expect(said["^DirText"]).toContain("Laisse-le tel quel");
    expect(said["^UninstallingText"]).toContain("Tes heures et tes réglages restent ici");
    expect(said.deleteAppData).toBe("Effacer aussi tes heures et tes réglages (définitif)");
    expect(said.olderOrUnknownVersionInstalled).toContain("Une ancienne version de Playprint Test");
  });

  test("looking into a setup finds what is missing in it", () => {
    const setup = readFileSync(program());
    expect(lookProblems(setup)).toEqual([]);
    const without = (bytes) => {
      const content = Buffer.from(unpack(setup));
      const at = content.indexOf(bytes);
      expect(at).toBeGreaterThan(0);
      content.fill(1, at, at + bytes.length);
      return lookProblems(setup, content).join();
    };
    const side = readFileSync("src-tauri/installer/images/side-150.bmp");
    expect(without(side)).toBe("The setup does not hold side-150.bmp.");
    expect(without(Buffer.from("Laisse-le tel quel", "utf16le"))).toContain("does not say « Laisse-le tel quel »");
    expect(without(Buffer.from("NullsoftInst"))).toContain("no uninstaller");
    const formal = Buffer.concat([unpack(setup), Buffer.from("\0Veuillez fermer\0", "utf16le")]);
    expect(lookProblems(setup, formal).join()).toContain("says « vous »: Veuillez fermer");
  });

  test("the real setup holds nothing of the limit of the test ones", () => {
    const real = join(folder, "real.exe");
    const { productName } = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
    build(real, productName);
    const [ours, tests] = [real, program()].map((file) => readFileSync(file));
    expect([productOf(ours), productOf(tests)]).toEqual(["Playprint", "Playprint Test"]);
    expect(lookProblems(ours)).toEqual([]);
    const held = unpack(ours);
    for (const word of ["PLAYPRINT_TEST_FOLDER", "passage-de-test", "version d'essai"]) {
      expect(held.includes(Buffer.from(word, "utf16le")), word).toBe(false);
      expect(unpack(tests).includes(Buffer.from(word, "utf16le")), word).toBe(true);
    }
    // The refusal of its uninstaller, packed once more inside.
    const refusal = Buffer.from("Pas pendant cet essai : choisis « Installer par-dessus ».", "utf16le");
    const last = (content) => unpack(content.subarray(content.indexOf("NullsoftInst") - 4));
    expect([held, last(held), last(unpack(tests))].map((one) => one.includes(refusal))).toEqual([false, false, true]);
    // And the look that a release goes through would say so, both ways.
    expect(lookProblems(ours, unpack(tests)).join()).toContain("it holds the limit of the tests");
    expect(lookProblems(tests, held).join()).toContain("may write outside of the folder of a pass");
    const renamed = Buffer.from(tests);
    const key = renamed.indexOf(Buffer.from("ProductName\0", "utf16le"));
    renamed.write("Playprint Tesr", renamed.indexOf(Buffer.from("Playprint Test", "utf16le"), key), "utf16le");
    expect(productOf(renamed)).toBe("Playprint Tesr");
    expect(lookProblems(renamed).join()).toContain("neither the real Playprint nor the one of the tests: Playprint Tesr");
  }, 30_000);

  test("only an older version has par-dessus checked", () => {
    for (const [installed, checked, first, second] of [
      ["9.0.0", "2", "Désinstaller l'ancienne version, puis installer", "Installer par-dessus (conseillé)"],
      ["9.0.10", "2", "Désinstaller l'ancienne version, puis installer", "Installer par-dessus (conseillé)"],
      ["9.1.0", "", "Désinstaller d'abord, puis installer", "Installer par-dessus"],
      ["9.2.0", "", "Désinstaller, puis installer l'ancienne", "Installer l'ancienne par-dessus"],
      ["10.0.0", "", "Désinstaller, puis installer l'ancienne", "Installer l'ancienne par-dessus"],
      ["", "", "Désinstaller d'abord, puis installer", "Installer par-dessus"],
      [undefined, "", "Désinstaller d'abord, puis installer", "Installer par-dessus"],
    ]) {
      const said = say(installed);
      const choice = [said.checked, said.uninstallBeforeInstalling, said.dontUninstall];
      expect(choice, `${installed}`).toEqual([checked, first, second]);
    }
  }, 30_000);

  test("an update says that it is one", () => {
    const progress = (said) => [said.MUI_TEXT_INSTALLING_TITLE, said.MUI_TEXT_INSTALLING_SUBTITLE];
    expect(progress(say("9.0.0"))).toEqual(["Installation en cours", "Encore un instant."]);
    expect(progress(say("9.0.0", "/UPDATE"))).toEqual(["Mise à jour en cours", "Playprint se rouvre tout seul."]);
  });

  test("each sentence fits in its box, on every screen", () => {
    const said = say("9.0.0");
    const newer = say("9.2.0");
    const { folderPage, window, progress, confirm } = parts;
    const line = (width) => ({ width, height: 0 });
    const page = { width: 300 };
    const product = (text) => text.replaceAll("{{product_name}}", PRODUCT);
    const boxes = [
      // The page of the progress has one line, and nothing else to say why it stopped.
      ...["appRunning", "failedToKillApp", "noPermissionToCloseApp", "webview2AbortError", "webview2Downloading", "webview2DownloadError", "webview2InstallError"].map((name) => [product(said[name]), line(progress[1006].width)]),
      ["Playprint garde sa version actuelle : ce disque est peut-être plein.", line(progress[1006].width)],
      // Radio buttons and boxes to tick: one line, their own square left out.
      ...[said, newer].flatMap((one) => [one.uninstallBeforeInstalling, one.dontUninstall]).map((text) => [text, line(270 - 14)]),
      ...[said.addOrReinstall, said.uninstallApp].map((text) => [text, line(270 - 14)]),
      ...[said.MUI_TEXT_FINISH_RUN, said.createDesktop].map((text) => [text, line(195 - 14)]),
      // Under the titles, and in the pages.
      ...["MUI_TEXT_DIRECTORY_SUBTITLE", "MUI_UNTEXT_CONFIRM_SUBTITLE", "chooseHowToInstall", "MUI_TEXT_INSTALLING_SUBTITLE"].map((name) => [said[name], line(window[1038].width)]),
      ...[said.olderOrUnknownVersionInstalled, said.newerVersionInstalled, said.alreadyInstalledLong].map((text) => [text, { ...page, height: 24 }]),
      [said["^DirText"], folderPage[1006]],
      [said["^UninstallingText"], confirm[1006]],
      [said["^UninstallingSubText"], line(confirm[1029].width)],
      [said.MUI_TEXT_WELCOME_INFO_TEXT, { width: 195, height: 130 }],
      [said.MUI_TEXT_FINISH_INFO_TEXT, { width: 195, height: 40 }],
    ];
    const texts = boxes.flatMap(([text, box]) =>
      SCREENS.map((dpi) => ({ text, dpi, bold: false, width: box.height ? box.width : 0, ...FONT })),
    );
    const measured = measure({ dialogs: [], texts }).texts;
    const tooBig = measured.flatMap(([x, y, wide, high], i) => {
      const [text, box] = boxes[Math.floor(i / SCREENS.length)];
      const [room, height] = [(box.width * x) / 4, box.height ? (box.height * y) / 8 : Infinity];
      return wide > room || high > height ? [`${texts[i].dpi}: ${text} (${wide} x ${high}, ${room} x ${height})`] : [];
    });
    expect(tooBig).toEqual([]);
    for (const name of ["MUI_TEXT_DIRECTORY_TITLE", "alreadyInstalled", "MUI_UNTEXT_CONFIRM_TITLE", "MUI_TEXT_INSTALLING_TITLE"]) {
      for (const { x, wide, dpi } of sizes(said[name], 0, FONT, true)) {
        expect(wide, `${name}, ${dpi}`).toBeLessThanOrEqual((window[1037].width * x) / 4);
      }
    }
  }, 30_000);

  test("the box to erase stays below the folder, on every screen", () => {
    const field = parts.confirm[1000];
    const box = confirmBox(template().confirm);
    const bottoms = (how) =>
      sizes("x", 0, how).map(({ dpi, y }) => [dpi, ((field.y + field.height) * y) / 8 - Math.trunc((box.y * dpi) / 96)]);
    for (const [dpi, over] of bottoms(FONT)) expect(over, `${dpi}`).toBeLessThan(0);
    // Why the setup keeps NSIS's font: the one of Windows 11 would touch it.
    expect(Object.fromEntries(bottoms(SEGOE))[144]).toBeGreaterThan(0);
    expect(readFileSync("src-tauri/installer/hooks.nsh", "utf8")).not.toMatch(/^\s*SetFont/m);
    // And its words fit in it, its square left out.
    for (const { dpi, wide } of sizes(say().deleteAppData)) {
      expect(wide, `${dpi}`).toBeLessThan(((box.width - 20) * dpi) / 96);
    }
  });

  test("the images have the size of their boxes at 100 % and 150 %", () => {
    const logo = parts.window[1046];
    for (const { dpi, x, y } of sizes("x").filter(({ dpi }) => dpi === 96 || dpi === 144)) {
      const pixels = ({ width, height }) => [Math.trunc((width * x) / 4 + 0.5), Math.trunc((height * y) / 8 + 0.5)];
      const set = dpi === 96 ? 100 : 150;
      const near = (name, box) =>
        SIZES[name].forEach((size, i) => expect(Math.abs(size - pixels(box)[i]), `${name} ${pixels(box)}`).toBeLessThan(2));
      near(`header-${set}.bmp`, logo);
      // Modern UI's Welcome.nsh and Finish.nsh.
      near(`side-${set}.bmp`, { width: 109, height: 193 });
    }
  });
});
