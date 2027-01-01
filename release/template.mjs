/** What we rely on in Tauri's template of the setup. It comes inside the package of its
 *  command, so a new version is seen here before anything is built. */
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const PACKAGE = "@tauri-apps/cli-win32-x64-msvc";
const READ = "Read what changed, then docs/RELEASING.md, \"At each new version of Tauri\".";

/** The files of the template, as text. */
export function template() {
  // The package of this PC is a neighbour of `cli`, which is what we install.
  const require = createRequire(createRequire(import.meta.url).resolve("@tauri-apps/cli/package.json"));
  const { version } = require(`${PACKAGE}/package.json`);
  const program = readFileSync(require.resolve(PACKAGE));
  /** What is around this line, up to the next empty byte on each side. */
  const around = (line) => {
    const at = program.indexOf(line);
    if (at < 0) throw new Error(`Tauri ${version}: nothing like « ${line} » in its template. ${READ}`);
    return program.toString("utf8", program.lastIndexOf(0, at) + 1, program.indexOf(0, at));
  };
  const pages = around("Var ReinstallPageCheck");
  const split = pages.indexOf("; Functions used to add a `Delete app data` checkbox");
  return {
    version,
    installer: around("!insertmacro MUI_PAGE_WELCOME"),
    reinstall: pages.slice(0, split),
    confirm: pages.slice(split),
    process: around("!macro CheckIfAppIsRunning"),
    words: around("LangString addOrReinstall ${LANG_FRENCH}"),
  };
}

/** Where the box that erases is, in pixels at 100 %. */
export function confirmBox(confirm) {
  const size = (name) => Number(new RegExp(`\\$\\{ScaleToDpi\\} (\\d+) \\$ConfirmPageDpi \\$Checkbox${name}`).exec(confirm)?.[1]);
  return { y: size("Y"), width: size("Width"), height: size("Height") };
}

/** The pages in the order the player meets them. */
const PAGES = [
  "MUI_PAGE_WELCOME",
  "MUI_PAGE_LICENSE",
  "MULTIUSER_PAGE_INSTALLMODE",
  "custom PageReinstall",
  "MUI_PAGE_DIRECTORY",
  "MUI_PAGE_STARTMENU",
  "MUI_PAGE_INSTFILES",
  "MUI_PAGE_FINISH",
  "MUI_UNPAGE_CONFIRM",
  "MUI_UNPAGE_INSTFILES",
];

/** Lines of `installer.nsi`, in this order, and what we lose without them. */
const ORDER = [
  ['!include "{{installer_hooks}}"', "the hooks come before everything they change"],
  ["Var UpdateMode", "the hooks know an update by it"],
  ['BrandingText "${COPYRIGHT}"', "without it, NSIS writes its own name at the bottom"],
  ['!define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"', "the side image"],
  ['!define MUI_HEADERIMAGE_BITMAP "${HEADERIMAGE}"', "the banner"],
  ['!define MUI_HEADERIMAGE_UNBITMAP "${UNINSTALLERHEADERIMAGE}"', "the banner of the uninstaller"],
  ["!insertmacro MUI_PAGE_WELCOME", "the first page"],
  ['!include "pages\\reinstall.nsh"', "its variable exists before our steps use it"],
  ["!define MUI_PAGE_CUSTOMFUNCTION_PRE Skip", "the page of the Start menu is never shown"],
  ["!define MUI_FINISHPAGE_NOAUTOCLOSE", "we undo it, so that the progress goes on by itself"],
  ["!insertmacro NSIS_HOOK_PREFINISHPAGE", "our section is the first one, and the refusal exists"],
  ["!insertmacro MUI_PAGE_FINISH", "the last page reads what we undid"],
  ["!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.ConfirmShow", "the box that erases"],
  ["!insertmacro MUI_UNPAGE_CONFIRM", "the page of the uninstaller"],
  ['!insertmacro MUI_LANGUAGE "{{this}}"', "NSIS's French comes before ours"],
  ["{{#each language_files}}", "our French comes after, and replaces it"],
  ['!include "webview2.nsh"', "its section comes after ours"],
  ["Section Install", "the program is written after our section"],
  ["!insertmacro NSIS_HOOK_PREINSTALL", "the copy of the old program"],
  ['!insertmacro CheckIfAppIsRunning "$INSTDIR\\${MAINBINARYNAME}.exe"', "Playprint is closed before it is replaced"],
  ['File "${MAINBINARYSRCPATH}"', "the program, after its copy"],
  ["!insertmacro NSIS_HOOK_POSTINSTALL", "the copy is removed after an installation by hand"],
  ["!insertmacro NSIS_HOOK_PREUNINSTALL", "what starts with Windows is kept through an update"],
  ["${If} $DeleteAppDataCheckboxState = 1", "the data is only erased when the box is ticked"],
  ["${AndIf} $UpdateMode <> 1", "an update never erases the data"],
  ['RmDir /r "$LOCALAPPDATA\\${BUNDLEID}"', "what the box erases"],
  ["!insertmacro NSIS_HOOK_POSTUNINSTALL", "the uninstaller closes by itself"],
];

const OTHERS = [
  ["reinstall", "Var ExistingVersionKind", "the sentence about the version that is there"],
  ["reinstall", "${If} $ReinstallPageCheck <> 2", "« Installer par-dessus » checked for an older version"],
  ["reinstall", 'StrCpy $ReinstallFirstOptionText "$(uninstallBeforeInstalling)"', "the first choice is to uninstall"],
  ["reinstall", 'StrCpy $ReinstallSecondOptionText "$(dontUninstall)"', "the second choice is to install over"],
  ["reinstall", "${If} $UpdateMode = 1\n    Goto reinst_done", "an update never uninstalls"],
  ["reinstall", 'nsis_tauri_utils::SemverCompare "${VERSION}" $ExistingVersion', "our comparison is the same as Tauri's"],
  ["confirm", "Var DeleteAppDataCheckboxState", "the box that erases"],
  ["confirm", "${If} $DeleteAppDataCheckboxState = 1", "the box is not ticked unless it was asked"],
  ["confirm", 'w "$(deleteAppData)"', "the words of that box"],
  ["process", "MessageBox MB_OKCANCEL $AppRunningPrompt", "the question when Playprint is open"],
  ["process", "RmShutdown", "how Playprint is closed"],
];

/** Everything that is not as we rely on, in words that say what to do. */
export function templateProblems(files, ours) {
  const flat = Object.fromEntries(
    Object.entries(files).map(([name, text]) => [name, text.replaceAll("\r\n", "\n")]),
  );
  const problems = [];
  const missing = (file, line, why) =>
    problems.push(`${file}: « ${line.replaceAll(/\s+/g, " ")} » is not there any more, or not in its place: ${why}.`);

  let from = 0;
  for (const [line, why] of ORDER) {
    const at = flat.installer.indexOf(line, from);
    if (at < 0) missing("installer.nsi", line, why);
    else from = at + line.length;
  }
  for (const [file, line, why] of OTHERS) if (!flat[file].includes(line)) missing(`${file}.nsh`, line, why);

  const pages = [...flat.installer.matchAll(/^\s*(?:!insertmacro (MUI_(?:UN)?PAGE_(?!CUSTOM)\w+|MULTIUSER_PAGE\w+)|Page (custom \w+))/gm)]
    .map(([, macro, custom]) => macro ?? custom);
  if (pages.join() !== PAGES.join()) problems.push(`installer.nsi: other pages than ours: ${pages.join(", ")}.`);
  const sections = [...flat.installer.matchAll(/^Section (\S+)/gm)].map(([, name]) => name);
  if (sections.join() !== "Install,Uninstall") problems.push(`installer.nsi: other sections: ${sections.join(", ")}.`);
  for (const own of [".onInstFailed", "RefuseFolderOfOthers", "un.SharperImages"]) {
    if (flat.installer.includes(`Function ${own}\n`)) problems.push(`installer.nsi: it has its own ${own} now.`);
  }
  for (const own of ["MUI_CUSTOMFUNCTION_GUIINIT", "MUI_CUSTOMFUNCTION_UNGUIINIT", "MUI_HEADERIMAGE_RIGHT"]) {
    if (flat.installer.includes(`!define ${own}`)) problems.push(`installer.nsi: it defines ${own} itself now.`);
  }
  const box = confirmBox(flat.confirm);
  if (box.y !== 100 || box.width !== 400 || box.height !== 25) {
    problems.push(`uninstall-confirm.nsh: the box that erases moved: ${JSON.stringify(box)}.`);
  }

  const named = (text) => [...text.matchAll(/^LangString (\w+) \$\{LANG_FRENCH\}/gm)].map(([, name]) => name);
  const theirs = named(flat.words);
  const said = named(ours);
  for (const name of theirs) if (!said.includes(name)) problems.push(`French.nsh: Tauri has a new sentence, ${name}. Say it with "tu".`);
  for (const name of said) {
    if (!/^(MUI_|own[A-Z])/.test(name) && !theirs.includes(name)) problems.push(`French.nsh: Tauri has no sentence ${name} any more.`);
  }
  return problems.map((problem) => `Tauri ${files.version}: ${problem} ${READ}`);
}
