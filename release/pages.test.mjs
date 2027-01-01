/** The pages that are shown out of sight must not be able to install anything. */
import { expect, test } from "vitest";
import { harmless } from "./pages.mjs";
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
