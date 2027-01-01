/** The real pages of the installer, to look at them without installing anything: the
 *  script that Tauri generated for the test identity, with our hooks, words and images,
 *  whose sections only wait. See scripts/pass/test-real.ps1, which opens them out of
 *  sight.
 *
 *  node release/pages.mjs <folder that is not there> */
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { makensis, run } from "./nsis.mjs";
import { NEW, OLD } from "./try-server.mjs";

/** What Tauri wrote for the last setup: `npm run update:build`, or any other build. */
const MADE = "target/release/nsis/x64";

/** The same pages, and no instruction that writes, registers or opens anything. The only
 *  thing left is what Modern UI does by itself: the language, in the key given here. */
export function harmless(script, { version, key, uninstaller, words }) {
  let text = script.replaceAll("\r\n", "\n");
  const change = (what, from, to) => {
    const next = text.replace(from, () => to);
    if (typeof from === "string" ? !text.includes(from) : !from.test(text)) throw new Error(`The generated script has no ${what} any more: these pages are not made.`);
    text = next;
  };
  const define = (name, value) => change(name, new RegExp(`^!define ${name} ".*"$`, "m"), `!define ${name} "${value}"`);
  const body = (start, lines) => change(start, new RegExp(`^${start}\\n[^]*?^(FunctionEnd|SectionEnd)$`, "m"), `${start}\n${lines}\n${start.split(" ")[0]}End`);
  if (!/^!define PRODUCTNAME "Playprint Test"$/m.test(text)) throw new Error("Only the pages of the test identity.");
  define("VERSION", version);
  define("VERSIONWITHBUILD", `${version}.0`);
  define("WINDOWSUNINSTKEY", `${key}\\uninstall`);
  define("MANUKEY", `${key}\\maker`);
  define("OUTFILE", `pages-${version}.exe`);
  body("Section Install", '  DetailPrint "Extraction : playprint-test.exe"\n  Sleep 1500\n  ; Packed inside, never written.\n  ${If} $INSTDIR == ""\n    WriteUninstaller "$INSTDIR\\uninstall.exe"\n  ${EndIf}');
  body("Section Uninstall", '  DetailPrint "Suppression : playprint-test.exe"\n  Sleep 1500\n  SetAutoClose true');
  body("Function RunMainBinary", "");
  body("Function .onInstSuccess", "");
  change("shortcut on the last page", "FUNCTION CreateOrUpdateDesktopShortcut", "FUNCTION RunMainBinary");
  change("include of the words", /^ *!include ".*\\French\.nsh"$/m, `!include "${words}"`);
  change("name", /^Name "\$\{PRODUCTNAME\}"$/m, `!uninstfinalize 'copy /b "%1" "${uninstaller}"'\nName "\${PRODUCTNAME}"`);
  for (const one of ["RunAsUser", "WriteReg", "CreateShortcut", "ExecWait", "RmDir /r"]) {
    if (text.includes(one)) throw new Error(`The generated script still holds ${one}.`);
  }
  return text;
}

/** Two programs and their uninstaller, in this folder. */
export function buildPages(folder, key) {
  if (!makensis || !existsSync(join(MADE, "installer.nsi"))) throw new Error("Tauri has not made a setup of the tests here yet: npm run update:build");
  mkdirSync(folder);
  for (const version of [OLD, NEW]) {
    const own = join(folder, version);
    cpSync(MADE, own, { recursive: true });
    // It looks for an old kind of setup among the programs of this PC: it only reads, and
    // the time it takes is part of what a page is.
    const reinstall = join(own, "pages/reinstall.nsh");
    writeFileSync(reinstall, readFileSync(reinstall, "utf8").replaceAll('HKLM "${WINDOWSUNINSTKEY}', 'HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall'));
    const words = join(own, "French.nsh");
    writeFileSync(words, `\ufeff${readFileSync("src-tauri/installer/French.nsh", "utf8")}`);
    const script = join(own, "installer.nsi");
    const text = harmless(readFileSync(script, "utf8"), { version, key, uninstaller: join(folder, `uninstall-${version}.exe`), words });
    writeFileSync(script, text);
    const made = run(makensis, "/V2", "/INPUTCHARSET", "UTF8", script);
    if (made.status !== 0) throw new Error(made.stdout + made.stderr);
    copyFileSync(join(own, `pages-${version}.exe`), join(folder, `pages-${version}.exe`));
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [folder, key] = process.argv.slice(2);
  buildPages(resolve(folder), key);
}
