/** The steps of `installer/hooks.nsh` around the program, on an invented disk
 *  where any of them can fail. No setup is run. */
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const source = readFileSync("src-tauri/installer/hooks.nsh", "utf8").split(/\r?\n/);
const PROGRAM = "playprint.exe";
const OLD = `${PROGRAM}.old`;

const between = (start, end) => {
  const lines = source.map((line) => line.trim());
  const from = lines.indexOf(start);
  expect(from, start).toBeGreaterThan(-1);
  return lines
    .slice(from + 1, lines.indexOf(end, from))
    .filter((line) => line && !line.startsWith(";"));
};
const steps = (name) =>
  name.startsWith("-")
    ? between(`Section "${name}"`, "SectionEnd")
    : source.some((line) => line.trim() === `Function ${name}`)
      ? between(`Function ${name}`, "FunctionEnd")
      : between(`!macro ${name}`, "!macroend");

/** `fails` says which steps do: "Rename playprint.exe.old". `by` is the Playprint
 *  that started the setup, `keys` what Windows says of each product, `free` the room
 *  on the disk in MB. The program weighs 20 MB. `dpi` is the one of the screen.
 *  `registry` is the list of what starts with Windows, by key. An error of before is
 *  always there: each step forgets it first.
 *  Who is asked what to do with a file that fails answers "Ignorer", if it is there. */
function setup(disk, fails = [], variables = { $UpdateMode: "1" }, { by, keys = {}, free = 1000, dpi = 96, registry = {}, only } = {}) {
  const pc = { disk: { ...disk }, ran: [], said: [], errors: true, variables, signs: 0, sealed: [], closed: [], looks: [], mayIgnore: true, registry: { ...registry } };
  const stack = [];
  const names = { NO_ROOM: "3", NOT_OURS: "4", NOBODY_WAITS: "5", NO_PROGRAM: "6", NOT_CLOSED: "7", NOT_INSTALLED: "--not-installed", PRODUCTNAME: "Playprint" };
  Object.assign(names, { OTHER_PRODUCT: "Playprint Test", OTHER_PROGRAM: "playprint-test.exe", NEXT_IMAGES_DPI: "120", STARTUP_LIST: "Run", STARTUP_APPROVED: "Approved" });
  const words = (line) =>
    [...line.matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map(([, quoted, single, word]) =>
      (quoted ?? single ?? word)
        .replaceAll("${PROGRAM}", "$INSTDIR\\${MAINBINARYNAME}.exe")
        .replaceAll("$INSTDIR\\${MAINBINARYNAME}", "playprint")
        .replaceAll("$INSTDIR\\", "")
        .replace(/\$\{(\w+)\}/g, (whole, name) => names[name] ?? whole),
    );
  const holds = ([what, sign, value]) => {
    if (what === "${Errors}") return pc.errors;
    if (what === "${FileExists}") return sign in pc.disk;
    if (sign === "<") return Number(variables[what]) < Number(variables[value]);
    if (sign === ">=") return Number(variables[what]) >= Number(value);
    const is = (variables[what] ?? "") === value;
    if (sign === "=" || sign === "==") return is;
    if (sign === "<>" || sign === "!=") return !is;
    throw new Error(`Unknown test: ${what} ${sign}`);
  };
  const works = (step, file) => {
    if (!fails.includes(`${step} ${file}`)) return true;
    pc.errors = true;
    return false;
  };
  const run = (name) => {
    // For each block still open: whether its lines are read.
    const open = [];
    for (const line of steps(name)) {
      const [step, ...rest] = words(line);
      if (step === "${EndIf}") {
        open.pop();
        continue;
      }
      // `!ifndef` is only used for what the uninstaller leaves out.
      if (step === "!endif") {
        open.pop();
        continue;
      }
      if (step === "${ElseIf}") {
        const before = open.pop();
        open.push(!before && open.every(Boolean) && holds(rest));
        continue;
      }
      const isRead = open.every(Boolean);
      if (step === "!if" || step === "!ifndef") {
        open.push(isRead && (step === "!ifndef" || (rest[0] === rest[2]) === (rest[1] === "==")));
        continue;
      }
      if (step === "${If}" || step === "${IfNot}") {
        open.push(isRead && holds(rest) === (step === "${If}"));
        continue;
      }
      if (!isRead) continue;
      const files = rest.filter((word) => !word.startsWith("/"));
      switch (step) {
        case "AllowSkipFiles":
          // For every file that the setup writes after this line.
          pc.mayIgnore = rest[0] !== "off";
          break;
        case "File":
        case "SetBrandingImage":
          // Only ever in the temporary folder of the setup.
          expect(line).toContain("$PLUGINSDIR\\");
          pc.looks.push(step);
          break;
        case "ClearErrors":
          pc.errors = false;
          break;
        case "StrCpy":
          variables[rest[0]] = rest[1];
          break;
        case "Delete":
          if (works(step, files[0])) Reflect.deleteProperty(pc.disk, files[0]);
          break;
        case "CopyFiles":
          pc.disk[files[1]] = works(step, files[0]) ? pc.disk[files[0]] : "half";
          break;
        case "Rename":
          if (!(files[0] in pc.disk) || files[1] in pc.disk) pc.errors = true;
          else if (works(step, files[0])) {
            pc.disk[files[1]] = pc.disk[files[0]];
            Reflect.deleteProperty(pc.disk, files[0]);
          }
          break;
        case "nsis_tauri_utils::RunAsUser":
          pc.ran.push(pc.disk[files[0]]);
          expect(rest[1]).toBe("--not-installed");
          break;
        case "MessageBox":
          pc.said.push(files[1]);
          break;
        case "${GetOptions}":
          variables[rest[2]] = by ? rest[1] : "";
          break;
        case "FileOpen":
          if (!(files[1] in pc.disk) || !works(step, files[1])) pc.errors = true;
          break;
        case "FileSeek":
          variables[rest[3]] = String(20 << 20);
          break;
        case "FileClose":
          break;
        case "${GetRoot}":
          variables[rest[1]] = "D:";
          break;
        case "${DriveSpace}":
          expect(variables[/\$\w+/.exec(rest[0])[0]], "the room is asked of no disk").toBe("D:");
          variables[rest[2]] = String(free);
          break;
        case "IntOp": {
          const [left, right] = [rest[1], rest[3]].map((word) => Number(variables[word] ?? word));
          variables[rest[0]] = String(rest[2] === "/" ? Math.trunc(left / right) : left + right);
          break;
        }
        case "!insertmacro":
          if (rest[0] === "SEAL") {
            pc.sealed.push(rest[1]);
            if (by.keeps === rest[1]) variables.$IsSealed = "0";
          } else run(rest[0]);
          break;
        case "WriteRegStr":
          pc.registry[rest[1]] = variables[rest[3]];
          break;
        case "DeleteRegValue":
          Reflect.deleteProperty(pc.registry, rest[1]);
          break;
        case "SetAutoClose":
          pc.closes = rest[0] === "true";
          break;
        case "ReadRegStr": {
          if (rest[2] === "Run") {
            variables[rest[0]] = pc.registry.Run ?? "";
            break;
          }
          const of = rest[2].split("\\").pop();
          variables[rest[0]] = keys[of] ?? "";
          break;
        }
        case "System::Call":
          if (rest[0].includes("GetDpiForWindow")) {
            stack.push(String(dpi));
          } else if (rest[0].includes("SetEvent(p $WaitedBy)")) {
            pc.signs++;
            pc.diskThen = { ...pc.disk };
            stack.push(by.isGone ? "0" : "1");
          } else if (rest[0].includes("WaitForSingleObject(p $Ending")) {
            stack.push(by.stays ? "258" : "0");
          } else if (rest[0].includes("CloseHandle")) {
            pc.closed.push(rest[0].match(/\$\w+/)[0]);
          } else {
            expect(rest[0]).toContain("WaitForSingleObject(p $Decision, i 0)");
            // Given to whoever asks first.
            stack.push(by.authorizes ? "258" : "0");
          }
          break;
        case "Pop":
          variables[rest[0]] = stack.pop();
          break;
        case "SetErrorLevel":
          pc.code = rest[0];
          break;
        case "Return":
          return true;
        case "Abort":
          return false;
        case "Quit":
          // Nothing else runs, `.onInstFailed` included.
          throw pc;
        default:
          throw new Error(`Unknown step: ${step}`);
      }
    }
    return true;
  };
  // As in Tauri's template: our section, the hook, the file, the other hook.
  try {
    if (only === "uninstall") {
      // As in Tauri's template: it removes the entry between our two hooks.
      run("NSIS_HOOK_PREUNINSTALL");
      if (variables.$UpdateMode !== "1") Reflect.deleteProperty(pc.registry, "Run");
      return run("NSIS_HOOK_POSTUNINSTALL"), pc;
    }
    if (only) return run(only), pc;
    run("-OwnFolder");
    // From here on, Tauri's sections write.
    pc.signsBefore = pc.signs;
    if (run("NSIS_HOOK_PREINSTALL")) {
      pc.disk[PROGRAM] = fails.includes("File") ? "half" : "new";
      if (!fails.includes("File") || pc.mayIgnore) return run("NSIS_HOOK_POSTINSTALL"), pc;
    }
    run(".onInstFailed");
  } catch (quit) {
    if (quit !== pc) throw quit;
  }
  return pc;
}

test("the old program stays beside the new one until that one has started", () => {
  const pc = setup({ [PROGRAM]: "old" });
  expect(pc.disk).toEqual({ [PROGRAM]: "new", [OLD]: "old" });
  // By hand, nothing would delete it.
  const byHand = setup({ [PROGRAM]: "half", [OLD]: "old" }, [], {});
  expect(byHand.disk).toEqual({ [PROGRAM]: "new" });
});

test("a file that fails cannot be ignored: the program would be half written", () => {
  for (const variables of [{ $UpdateMode: "1" }, {}]) {
    const pc = setup({ [PROGRAM]: "old" }, ["File"], variables);
    const why = "`AllowSkipFiles off` is lost: « Ignorer » ends the installation on a broken program";
    expect(pc.mayIgnore, why).toBe(false);
  }
});

test("a setup that stops puts the old program back, and opens it", () => {
  const pc = setup({ [PROGRAM]: "old", [OLD]: "older" }, ["File"]);
  expect([pc.disk, pc.ran, pc.said]).toEqual([{ [PROGRAM]: "old" }, ["old"], []]);
});

test("a program that may be broken is never run", () => {
  for (const fails of [`Rename ${OLD}`, `Delete ${PROGRAM}`]) {
    const pc = setup({ [PROGRAM]: "old" }, ["File", fails]);
    expect(pc.disk[OLD], fails).toBe("old");
    expect(pc.ran, fails).toEqual([]);
    expect(pc.said.join(), fails).toContain("tes heures sont intactes");
  }
  // There was no program to keep.
  const pc = setup({}, ["File"]);
  expect([pc.ran, pc.said.length]).toEqual([[], 1]);
});

test("without a whole copy, the program is not touched", () => {
  for (const fails of [`CopyFiles ${PROGRAM}`, `Rename ${OLD}.part`, `Delete ${OLD}`]) {
    const pc = setup({ [PROGRAM]: "old", [OLD]: "older" }, [fails]);
    expect([pc.disk[PROGRAM], pc.ran, pc.said], fails).toEqual(["old", ["old"], []]);
    expect(pc.disk[OLD], fails).not.toBe("half");
  }
});

test("a setup run by hand opens nothing after a failure", () => {
  const pc = setup({ [PROGRAM]: "old" }, ["File"], {});
  expect([pc.ran, pc.said]).toEqual([[], []]);
});

const update = (disk, fails, by, more) => setup(disk, fails, { $UpdateMode: "1" }, { by, ...more });
const yes = { authorizes: true };
const failed = (variables) => setup({ [PROGRAM]: "old" }, [], variables, { only: ".onInstFailed" }).ran;

test("the setup writes nothing until Playprint authorizes it and ends", () => {
  const pc = update({ [PROGRAM]: "old", [OLD]: "older" }, [], yes);
  expect([pc.signsBefore, pc.sealed.length, pc.closed]).toEqual([1, 3, pc.sealed]);
  expect([pc.signs, pc.diskThen, pc.code]).toEqual([1, { [PROGRAM]: "old", [OLD]: "older" }, undefined]);
  expect(pc.disk).toEqual({ [PROGRAM]: "new", [OLD]: "old" });
});

test("without an authorization the setup touches nothing and opens nothing", () => {
  const disk = { [PROGRAM]: "old", [OLD]: "older" };
  for (const [name, code, signs, fails, by, more] of [
    ["not authorized", "5", 1, [], {}],
    ["nobody there", "5", 1, [], { isGone: true, authorizes: true }],
    ["handles that pass on", "5", 0, [], { ...yes, keeps: "$Decision" }],
    ["unreadable program", "6", 0, [`FileOpen ${PROGRAM}`], yes],
    ["no room", "3", 0, [], yes, { free: 55 }],
  ]) {
    const pc = update(disk, fails, by, more);
    expect([pc.disk, pc.ran, pc.said, pc.signs, pc.code], name).toEqual([disk, [], [], signs, code]);
  }
  expect(update(disk, [], yes, { free: 56 }).disk[PROGRAM]).toBe("new");
  const missing = update({}, [], yes);
  expect([missing.disk, missing.ran, missing.code]).toEqual([{}, [], "6"]);
});

test("once authorized, a failure opens the Playprint that is there", () => {
  for (const [fails, by, code] of [
    [[`CopyFiles ${PROGRAM}`], yes, "3"],
    [[`Rename ${OLD}.part`], yes, "3"],
    [[], { authorizes: true, stays: true }, "7"],
    [["File"], yes, undefined],
  ]) {
    const pc = update({ [PROGRAM]: "old" }, fails, by);
    expect([pc.disk, pc.ran, pc.said, pc.code], code).toEqual([{ [PROGRAM]: "old" }, ["old"], [], code]);
  }
});

test("a setup that stops before our steps does not open a second Playprint", () => {
  const pc = { $UpdateMode: "1", $WaitedBy: "12" };
  expect(failed(pc)).toEqual([]);
  expect(failed({ ...pc, $IsAuthorized: "1" })).toEqual(["old"]);
  expect(failed({ $UpdateMode: "1" })).toEqual(["old"]);
});

test("the folder of the other identity is refused before anything is written", () => {
  const uninstaller = "uninstall.exe";
  const here = '"uninstall.exe"';
  const refused = [
    [{ "playprint-test.exe": "other" }, {}],
    [{ "playprint-test.exe": "other", [PROGRAM]: "old", [uninstaller]: "x" }, { Playprint: here }],
    [{ [uninstaller]: "x" }, {}],
    [{ [uninstaller]: "x", [PROGRAM]: "old" }, { "Playprint Test": here }],
  ];
  for (const [disk, keys] of refused) {
    for (const variables of [{}, { $UpdateMode: "1" }]) {
      const pc = setup(disk, [], variables, { keys });
      expect([pc.disk, pc.ran, pc.said.length, pc.code]).toEqual([disk, [], 1, "4"]);
      // Playprint says it itself.
      const asked = setup(disk, [], variables, { keys, by: yes });
      expect([asked.disk, asked.said, asked.signs]).toEqual([disk, [], 0]);
    }
  }
  const ours = setup({ [uninstaller]: "x" }, [], {}, { keys: { Playprint: here } });
  expect(ours.disk[PROGRAM]).toBe("new");
});

// The words and the images may come in any order: one sets variables and reads the
// registry, the other reads the scale of the screen and writes two files. Neither reads
// what the other made, and both are over before the first page.
test("before the first page, the refusal comes before the look", () => {
  const first = "RefuseFolderOfOthers";
  const other = { "playprint-test.exe": "other" };
  const refused = setup(other, [], {}, { only: first, dpi: 144 });
  expect([refused.disk, refused.code, refused.looks]).toEqual([other, "4", []]);
  expect(refused.variables.$Doing).toBeUndefined();

  const disk = { [PROGRAM]: "old" };
  const sharp = setup(disk, [], {}, { only: first, dpi: 144 });
  expect([sharp.disk, sharp.looks]).toEqual([disk, ["File", "SetBrandingImage", "File"]]);
  expect(sharp.variables.$Doing).toBe("$(ownInstalling)");
  expect(setup(disk, [], {}, { only: first, dpi: 96 }).looks).toEqual([]);
  expect(steps("un.SharperImages")).toEqual(["!insertmacro REFUSE_INSIDE_SETUP", "!insertmacro SHARPER_IMAGES"]);
  expect(source).toContain("!define MUI_CUSTOMFUNCTION_GUIINIT RefuseFolderOfOthers");
  expect(source).toContain("!define MUI_CUSTOMFUNCTION_UNGUIINIT un.SharperImages");
});

test("the progress goes on by itself, and the uninstaller closes", () => {
  // Read by the last page, which Tauri inserts right after this hook.
  expect(steps("NSIS_HOOK_PREFINISHPAGE")).toContain("!undef MUI_FINISHPAGE_NOAUTOCLOSE");
  // After everything that can fail.
  expect(steps("NSIS_HOOK_POSTUNINSTALL").at(-1)).toBe("SetAutoClose true");
});

test("our section starts with what can refuse, and looks at nothing else", () => {
  const own = steps("-OwnFolder");
  const refusals = ["!insertmacro REFUSE_FOLDER_OF_OTHERS", "!insertmacro REFUSE_OUTSIDE_PASS"];
  expect(own.slice(0, 2), "a refusal is lost, or comes after something else").toEqual(refusals);
  expect(steps("RefuseFolderOfOthers").slice(0, 2), "a refusal no longer comes first").toEqual(refusals);
  expect(own.join()).not.toMatch(/SHARPER_IMAGES|CHOOSE_WORDS/);
});

test("what starts with Windows is kept when the setup runs the old uninstaller, and not otherwise", () => {
  const registry = { Run: "playprint --hidden", Approved: "off" };
  const removed = (from, variables, disk = {}) =>
    setup(disk, [], { ...variables, $EXEDIR: from }, { registry, only: "uninstall" });
  // Started by the setup, the uninstaller stays in the folder of Playprint.
  const bySetup = removed("$INSTDIR", {});
  expect(bySetup.registry, "a new version forgets that Playprint opens with Windows").toEqual(registry);
  const none = setup({}, [], { $EXEDIR: "$INSTDIR" }, { registry: { Approved: "off" }, only: "uninstall" });
  expect(none.registry, "an entry appears that was not there").toEqual({ Approved: "off" });
  // Started by the player, it works from a copy.
  const byPlayer = removed("elsewhere", {});
  expect(byPlayer.registry, "a trace stays in Windows").toEqual({});
  expect(removed("elsewhere", { $UpdateMode: "1" }).registry, "an update forgets the choice").toEqual(registry);
  for (const pc of [bySetup, byPlayer]) expect(pc.closes, "the window stays open").toBe(true);
  const copies = removed("elsewhere", {}, { [OLD]: "old", [`${OLD}.part`]: "half" });
  expect(copies.disk, "a copy of the old program stays").toEqual({});
});

test("the look says where the image is, and the language in French", () => {
  for (const line of ["!define MUI_HEADERIMAGE_RIGHT", '!define MUI_LANGDLL_WINDOWTITLE "Langue"', '!define MUI_LANGDLL_INFO "Choisis une langue."']) {
    expect(source, "what the window looks like is lost").toContain(line);
  }
});
