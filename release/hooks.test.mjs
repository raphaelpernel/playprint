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
    .filter((line) => line && !/^(;|AllowSkipFiles)/.test(line));
};
const steps = (name) =>
  name.startsWith(".") ? between(`Function ${name}`, "FunctionEnd") : between(`!macro ${name}`, "!macroend");

/** `fails` says which steps do: "Rename playprint.exe.old". `waits` is the event of
 *  the Playprint that started the setup, `keys` what Windows says of each product. */
function setup(disk, fails = [], variables = { $UpdateMode: "1" }, { waits, keys = {} } = {}) {
  const pc = { disk: { ...disk }, ran: [], said: [], errors: false, variables, signs: 0 };
  const stack = [];
  const names = { NO_ROOM: "3", NOT_OURS: "4", NOBODY_WAITS: "5", PRODUCTNAME: "Playprint" };
  Object.assign(names, { OTHER_PRODUCT: "Playprint Test", OTHER_PROGRAM: "playprint-test.exe" });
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
      const isRead = open.every(Boolean);
      if (step === "${If}" || step === "${IfNot}") {
        open.push(isRead && holds(rest) === (step === "${If}"));
        continue;
      }
      if (!isRead) continue;
      const files = rest.filter((word) => !word.startsWith("/"));
      switch (step) {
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
          break;
        case "MessageBox":
          pc.said.push(files[1]);
          break;
        case "${GetOptions}":
          variables[rest[2]] = waits ?? "";
          break;
        case "ReadRegStr": {
          const of = rest[2].split("\\").pop();
          variables[rest[0]] = keys[of] ?? "";
          break;
        }
        case "System::Call":
          if (rest[0].includes("OpenEventW")) stack.push(pc.isGone ? "0" : "7");
          else if (rest[0].includes("SetEvent")) pc.signs++;
          else expect(rest[0]).toContain("CloseHandle");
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
  pc.isGone = fails.includes("wait");
  // As in Tauri's template: our section, the hook, the file, the other hook.
  try {
    run("REFUSE_FOLDER_OF_OTHERS");
    if (run("NSIS_HOOK_PREINSTALL")) {
      pc.signsBefore = pc.signs;
      pc.disk[PROGRAM] = fails.includes("File") ? "half" : "new";
      if (!fails.includes("File")) return run("NSIS_HOOK_POSTINSTALL"), pc;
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

const waited = { $UpdateMode: "1" };

test("Playprint is told to close once everything that can refuse is behind", () => {
  const pc = setup({ [PROGRAM]: "old" }, [], { ...waited }, { waits: "e" });
  expect([pc.signs, pc.signsBefore, pc.code]).toEqual([1, 1, undefined]);
  expect(pc.disk).toEqual({ [PROGRAM]: "new", [OLD]: "old" });
  // Later, it is closed: the setup opens it again.
  const late = setup({ [PROGRAM]: "old" }, ["File"], { ...waited }, { waits: "e" });
  expect([late.disk, late.ran, late.signs]).toEqual([{ [PROGRAM]: "old" }, ["old"], 1]);
});

test("a setup that stops before that opens nothing: Playprint never closed", () => {
  for (const [fails, code] of [
    [`CopyFiles ${PROGRAM}`, "3"],
    [`Rename ${OLD}.part`, "3"],
    ["wait", "5"],
  ]) {
    const pc = setup({ [PROGRAM]: "old" }, [fails], { ...waited }, { waits: "e" });
    expect([pc.disk, pc.ran, pc.said, pc.signs, pc.code], fails).toEqual([{ [PROGRAM]: "old" }, [], [], 0, code]);
  }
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
      const update = setup(disk, [], variables, { keys, waits: "e" });
      expect([update.disk, update.said, update.signs]).toEqual([disk, [], 0]);
    }
  }
  const ours = setup({ [uninstaller]: "x" }, [], {}, { keys: { Playprint: here } });
  expect(ours.disk[PROGRAM]).toBe("new");
});
