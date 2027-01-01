/** Fails as soon as a new version of Tauri's command changes what our installer relies
 *  on, and says what. */
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { template, templateProblems } from "./template.mjs";

const ours = readFileSync("src-tauri/installer/French.nsh", "utf8");
const files = template();
/** The same template, with one thing changed in one file. */
const changed = (file, from, to) => {
  expect(files[file], from).toContain(from);
  return templateProblems({ ...files, [file]: files[file].replaceAll(from, to) }, ours);
};

test("Tauri's template is the one our installer was made for", () => {
  expect(templateProblems(files, ours)).toEqual([]);
});

test.each([
  ["a variable of the page already installed", "reinstall", "ReinstallPageCheck", "ReinstallChoice", "par-dessus"],
  ["the variable of an update", "installer", "UpdateMode", "Updating", "Var UpdateMode"],
  ["the variable of the box that erases", "installer", "DeleteAppDataCheckboxState", "EraseState", "only erased when"],
  ["an update that would erase", "installer", "${AndIf} $UpdateMode <> 1", "", "never erases"],
  ["the box that erases, moved", "confirm", "${ScaleToDpi} 100", "${ScaleToDpi} 80", "moved"],
  ["a page more", "installer", "; 7. Installation page", "!insertmacro MUI_PAGE_COMPONENTS", "MUI_PAGE_COMPONENTS"],
  ["a page less", "installer", "!insertmacro MUI_PAGE_DIRECTORY", "", "other pages"],
  ["our section no longer first", "installer", "  !insertmacro NSIS_HOOK_PREFINISHPAGE", "", "our section is the first"],
  ["a section more", "installer", "; Arguments passed with", "Section Extra\r\nSectionEnd\r\n;", "Extra"],
  ["the progress left open another way", "installer", "MUI_FINISHPAGE_NOAUTOCLOSE", "MUI_KEEP", "goes on by itself"],
  ["its own failure", "installer", "Function .onInstSuccess\r\n", "Function .onInstFailed\r\n", ".onInstFailed"],
  ["a new sentence", "words", "LangString older ${LANG_FRENCH}", "LangString oldest ${LANG_FRENCH}", "oldest"],
])("%s is told", (_, file, from, to, said) => {
  const problems = changed(file, from, to);
  expect(problems.join("\n")).toContain(said);
  for (const problem of problems) expect(problem).toMatch(/^Tauri \d.*docs\/RELEASING\.md/s);
});
