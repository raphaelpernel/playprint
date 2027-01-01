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

/** The same template, without the line that comes right before this page. */
const without = (line, page) => {
  const at = files.installer.lastIndexOf(line, files.installer.indexOf(page));
  expect(at, `${line} before ${page}`).toBeGreaterThan(0);
  const installer = files.installer.slice(0, at) + files.installer.slice(at + line.length);
  return templateProblems({ ...files, installer }, ours).join("\n");
};

test.each(["MUI_PAGE_WELCOME", "MUI_PAGE_LICENSE", "MULTIUSER_PAGE_INSTALLMODE", "MUI_PAGE_DIRECTORY", "MUI_PAGE_STARTMENU", "MUI_PAGE_FINISH"])(
  "an update that would stop on %s is told",
  (page) => {
    const said = without("!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive", `!insertmacro ${page}`);
    expect(said).toContain(`${page} no longer calls « PRE SkipIfPassive »: an update from Playprint stops on this page`);
  },
);

test.each([
  ["PRE un.SkipIfPassive", "an uninstaller without questions stops"],
  ["SHOW un.ConfirmShow", "the box that erases is not there"],
  ["LEAVE un.ConfirmLeave", "the box that erases is ticked for nothing"],
])("the confirmation without « %s » is told", (call, lost) => {
  const said = without(`!define MUI_PAGE_CUSTOMFUNCTION_${call}`, "!insertmacro MUI_UNPAGE_CONFIRM");
  expect(said).toContain(`MUI_UNPAGE_CONFIRM no longer calls « ${call} »: ${lost}`);
});

test.each([
  ["the state of the box, no longer read", "confirm", "${BM_GETCHECK} 0 0 $DeleteAppDataCheckboxState", "${BM_GETCHECK} 0 0 $0", "what the player ticked is carried"],
  ["its window, no longer kept", "confirm", "  Pop $DeleteAppDataCheckbox\r\n", "", "its state is read from the box"],
  ["pages that an update no longer skips", "installer", "Function SkipIfPassive\r\n  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}", "Function SkipIfPassive", "an update from Playprint shows no page"],
  ["an update that asks for no page", "installer", '"/P" $PassiveMode', '"/Q" $PassiveMode', "asks for no page with /P"],
  ["an update that says so", "installer", '"/UPDATE" $UpdateMode', '"/U" $UpdateMode', "says that it is one with /UPDATE"],
  ["the folder given with /D", "installer", "StrCpy $CmdLineInstallDir $INSTDIR", "", "the folder that a pass gives"],
  ["Playprint that opens again", "installer", '"/R" $LaunchArgs', '"/S" $LaunchArgs', "opens again after an update"],
  ["a progress that stays", "installer", "  ${If} $PassiveMode = 1\r\n    SetAutoClose true", "  ${If} $PassiveMode = 1", "progress of an update closes"],
])("%s: what is lost is told", (_, file, from, to, lost) => {
  expect(changed(file, from, to).join("\n")).toContain(lost);
});

test("no line of the template can go without a word", () => {
  const unseen = [];
  for (const file of ["installer", "reinstall", "confirm", "process"]) {
    const lines = files[file].split("\r\n");
    for (const [at, line] of lines.entries()) {
      if (!line.trim() || line.trim().startsWith(";")) continue;
      const rest = lines.filter((_, i) => i !== at).join("\r\n");
      if (templateProblems({ ...files, [file]: rest }, ours).length === 0) unseen.push(`${file}: ${line}`);
    }
  }
  expect(unseen).toEqual([]);
}, 60_000);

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
