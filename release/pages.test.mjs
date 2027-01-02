/** The pages that are shown out of sight must not be able to install anything. */
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";
import { compile, makensis } from "./nsis.mjs";
import { MADE, OF_NSIS, buildPages, foreignKeys, harmless } from "./pages.mjs";
import { template } from "./template.mjs";

const how = { version: "9.0.0", key: "Software\\essai", uninstaller: "un.exe", words: "mots.nsh" };
/** As Tauri fills it for the test identity. */
const script = (product) =>
  template()
    .installer.replaceAll("\r\n", "\n")
    .replaceAll("{{product_name}}", product)
    .replace(/^!insertmacro MUI_LANGUAGE "\{\{this\}\}"$/m, 'LangString before 0 ""\n!include "x\\French.nsh"');

test("the pages write, register and open nothing", () => {
  const made = harmless(script("Playprint Test"), how);
  for (const page of ["MUI_PAGE_WELCOME", "Page custom PageReinstall", "MUI_PAGE_DIRECTORY", "MUI_PAGE_INSTFILES", "MUI_PAGE_FINISH", "MUI_UNPAGE_CONFIRM", "NSIS_HOOK_PREFINISHPAGE"]) {
    expect(made).toContain(page);
  }
  expect(made).not.toMatch(/^\s*(WriteReg|DeleteReg|CreateShortcut|ExecWait|Exec|File|Rename|Delete|RmDir)\b/im);
  expect(made).not.toContain("RunAsUser");
  expect(made).toContain('!define WINDOWSUNINSTKEY "Software\\essai\\uninstall"');
  expect(made).toContain('!define MANUKEY "Software\\essai\\maker"');
});

test("never those of the real Playprint, nor of a script that changed", () => {
  expect(() => harmless(script("Playprint"), how)).toThrow("test identity");
  const other = script("Playprint Test").replace("Section Install\n", "Section Setup\n");
  expect(() => harmless(other, how)).toThrow("Section Install");
});

test("a key of this PC is seen in what was compiled, whoever includes it", () => {
  const text = (...lines) => Buffer.from(lines.join("\0"), "utf16le");
  const real = "SOFTWARE\\Microsoft\\EdgeUpdate";
  expect(foreignKeys(text("Software\\essai\\uninstall\\", "Un titre"), "Software\\essai")).toEqual([]);
  expect(foreignKeys(text("Software\\essai\\uninstall", real), "Software\\essai")).toEqual([real]);
  expect(foreignKeys(Buffer.concat([Buffer.from([1]), text(real)]), "Software\\essai")).toEqual([real]);
  // Its name alone is not its place.
  expect(foreignKeys(text("Software\\essai2\\a"), "Software\\essai")).toEqual(["Software\\essai2\\a"]);
});

// The script of the last setup that was built: only one of the test identity makes pages.
const last = join(MADE, "installer.nsi");
const ofTests = existsSync(last) && /^!define PRODUCTNAME "Playprint Test"\r?$/m.test(readFileSync(last, "utf8"));

test.skipIf(!makensis || !ofTests)("the programs and their uninstaller, with all they include, know no key of this PC but those of NSIS", () => {
  const folder = mkdtempSync(join(tmpdir(), "playprint-real-pages-"));
  try {
    // Those of NSIS, in the program itself and not in what it unpacks. The setups hold
    // one more, which is their uninstaller.
    const [script, empty] = ["vide.nsi", "vide.exe"].map((name) => join(folder, name));
    writeFileSync(script, 'Unicode true\nSetCompressor /SOLID lzma\nRequestExecutionLevel user\nOutFile "${OUT}"\nSection\nSectionEnd\n');
    expect(compile(script, { OUT: empty })).toBeNull();
    expect(foreignKeys(readFileSync(empty), "Software\\essai").sort()).toEqual([...OF_NSIS].sort());

    const programs = buildPages(join(folder, "sonde"), "Software\\essai");
    expect(programs.map(({ name }) => name)).toEqual(["pages-9.0.0.exe", "uninstall-9.0.0.exe", "pages-9.1.0.exe", "uninstall-9.1.0.exe"]);
    for (const { name, content } of programs) {
      expect(foreignKeys(content, "Software\\essai").sort(), name).toEqual(name.startsWith("pages") ? [...OF_NSIS].sort() : []);
      expect(content.includes(Buffer.from("Software\\essai\\", "utf16le")), name).toBe(true);
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}, 30_000);
