/** What we rely on in Tauri's template of the setup. It comes inside the package of its
 *  command, so a new version is seen here before anything is built. */
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";
import { KNOWN } from "./template-known.mjs";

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
    reinstall: pages.slice(pages.indexOf("; Custom page asking"), split),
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

/** The pages in the order the player meets them, and what each one calls: Modern UI
 *  gives these names to the next page only. */
const PAGES = {
  MUI_PAGE_WELCOME: ["PRE SkipIfPassive"],
  MUI_PAGE_LICENSE: ["PRE SkipIfPassive"],
  MULTIUSER_PAGE_INSTALLMODE: ["PRE SkipIfPassive"],
  "custom PageReinstall PageLeaveReinstall": [],
  MUI_PAGE_DIRECTORY: ["PRE SkipIfPassive"],
  MUI_PAGE_STARTMENU: ["PRE SkipIfPassive", "PRE Skip"],
  MUI_PAGE_INSTFILES: [],
  MUI_PAGE_FINISH: ["PRE SkipIfPassive"],
  MUI_UNPAGE_CONFIRM: ["SHOW un.ConfirmShow", "LEAVE un.ConfirmLeave", "PRE un.SkipIfPassive"],
  MUI_UNPAGE_INSTFILES: [],
};
/** What is lost with each of them. */
const LOST = {
  "PRE SkipIfPassive": "an update from Playprint stops on this page and waits for a click",
  "PRE Skip": "the page of the Start menu is shown",
  "PRE un.SkipIfPassive": "an uninstaller without questions stops on this page",
  "SHOW un.ConfirmShow": "the box that erases is not there",
  "LEAVE un.ConfirmLeave": "the box that erases is ticked for nothing: the data stays",
};
/** Each page, with the functions defined since the page before. */
function pagesOf(installer) {
  const lines = /^\s*(?:!define MUI_PAGE_CUSTOMFUNCTION_(\w+ \S+)|!insertmacro (MUI_(?:UN)?PAGE_(?!CUSTOM)\w+|MULTIUSER_PAGE\w+)|Page (custom .*))$/gm;
  const pages = [];
  let calls = [];
  for (const [, call, macro, custom] of installer.replaceAll(/^(\s*!insertmacro \w+) .*$/gm, "$1").matchAll(lines)) {
    if (call) calls.push(call);
    else {
      pages.push([macro ?? custom.trim(), calls]);
      calls = [];
    }
  }
  return pages;
}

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
  ["!insertmacro DeleteAppUserModelId", "the shortcuts are removed"],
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
  ["confirm", "p $ConfirmPageDialog, p0, p0, p0) p .s'\n  Pop $DeleteAppDataCheckbox\n", "its state is read from the box that was made"],
  ["confirm", "Function un.ConfirmLeave\n  SendMessage $DeleteAppDataCheckbox ${BM_GETCHECK} 0 0 $DeleteAppDataCheckboxState\nFunctionEnd", "what the player ticked is carried to what erases"],
  ["installer", "Function SkipIfPassive\n  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}\nFunctionEnd", "an update from Playprint shows no page"],
  ["installer", "Function un.SkipIfPassive\n  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}\nFunctionEnd", "an uninstaller without questions shows no page"],
  ["installer", 'Function .onInit\n  ${GetParameters} $InstallerArgs\n  ${GetOptions} $InstallerArgs "/P" $PassiveMode\n  ${IfNot} ${Errors}\n    StrCpy $PassiveMode 1\n  ${EndIf}', "the update asks for no page with /P"],
  ["installer", 'StrCpy $NoShortcutMode 1\n  ${EndIf}\n\n  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode\n  ${IfNot} ${Errors}\n    StrCpy $UpdateMode 1\n  ${EndIf}', "the update says that it is one with /UPDATE"],
  ["installer", '${GetOptions} $InstallerArgs "/NS" $NoShortcutMode\n  ${IfNot} ${Errors}\n    StrCpy $NoShortcutMode 1', "a pass asks for no shortcut with /NS"],
  ["installer", '${un.GetParameters} $InstallerArgs\n  ${GetOptions} $InstallerArgs "/P" $PassiveMode\n  ${IfNot} ${Errors}\n    StrCpy $PassiveMode 1\n  ${EndIf}\n\n  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode\n  ${IfNot} ${Errors}\n    StrCpy $UpdateMode 1', "the uninstaller knows that it is part of an update"],
  ["installer", "${If} $PassiveMode = 1\n    SetAutoClose true", "the progress of an update closes by itself"],
  ["installer", '${GetOptions} $InstallerArgs "/R" $LaunchArgs', "Playprint opens again after an update"],
  ["installer", 'nsis_tauri_utils::RunAsUser "$INSTDIR\\${MAINBINARYNAME}.exe" "$LaunchArgs"', "Playprint opens again after an update"],
  ["installer", "StrCpy $CmdLineInstallDir $INSTDIR", "the folder that a pass gives with /D is kept"],
  ["installer", "Call RestorePreviousInstallLocation", "an update goes where Playprint is"],
  ["process", "MessageBox MB_OKCANCEL $AppRunningPrompt", "the question when Playprint is open"],
  ["process", "RmShutdown", "how Playprint is closed"],
];

/** The template in pieces: each function, section and macro, then what is around them.
 *  Without its comments nor its margins. */
function pieces(files) {
  const found = {};
  for (const file of ["installer", "reinstall", "confirm", "process"]) {
    let piece = "around";
    for (const line of files[file].split("\n").map((line) => line.trim())) {
      if (!line || line.startsWith(";")) continue;
      const start = /^(?:Function|Section|!macro) (\S+)/.exec(line);
      if (start) piece = start[1];
      (found[`${file}: ${piece}`] ??= []).push(line);
      if (/^(FunctionEnd|SectionEnd|!macroend)/.test(line)) piece = "around";
    }
  }
  const print = (lines) => createHash("sha256").update(lines.join("\n")).digest("hex").slice(0, 16);
  return Object.fromEntries(Object.entries(found).map(([name, lines]) => [name, print(lines)]));
}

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

  const pages = pagesOf(flat.installer);
  const there = pages.map(([name]) => name).join(", ");
  if (there !== Object.keys(PAGES).join(", ")) problems.push(`installer.nsi: other pages than ours: ${there}.`);
  for (const [name, calls] of pages) {
    const wanted = PAGES[name] ?? [];
    for (const call of wanted) {
      if (!calls.includes(call)) problems.push(`installer.nsi: ${name} no longer calls « ${call} »: ${LOST[call]}.`);
    }
    for (const call of calls) if (!wanted.includes(call)) problems.push(`installer.nsi: ${name} now calls « ${call} ».`);
  }
  const sections = [...flat.installer.matchAll(/^Section (\S+)/gm)].map(([, name]) => name);
  if (sections.join() !== "Install,Uninstall") problems.push(`installer.nsi: other sections: ${sections.join(", ")}.`);
  for (const own of [".onInstFailed", "RefuseFolderOfOthers", "un.SharperImages"]) {
    if (flat.installer.includes(`Function ${own}\n`)) problems.push(`installer.nsi: it has its own ${own} now.`);
  }
  for (const own of ["MUI_CUSTOMFUNCTION_GUIINIT", "MUI_CUSTOMFUNCTION_UNGUIINIT", "MUI_HEADERIMAGE_RIGHT"]) {
    if (flat.installer.includes(`!define ${own}`)) problems.push(`installer.nsi: it defines ${own} itself now.`);
  }
  // Whatever the lines above do not name.
  const now = pieces(flat);
  for (const name of new Set([...Object.keys(KNOWN), ...Object.keys(now)])) {
    const [print, why] = KNOWN[name] ?? [];
    if (now[name] === print) continue;
    const what = !print ? "is new" : now[name] ? "changed" : "is gone";
    problems.push(`${name} ${what}${why ? `. It decides ${why}` : ""}. Compare it with the version before.`);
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

/** `node release/template.mjs`: the prints of the template that is installed, for
 *  `template-known.mjs`, once what changed was read. */
if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const files = Object.fromEntries(Object.entries(template()).map(([name, text]) => [name, text.replaceAll("\r\n", "\n")]));
  for (const [name, print] of Object.entries(pieces(files))) console.log(`${print} ${name}`);
}
