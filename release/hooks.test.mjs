/** The steps of `installer/hooks.nsh` around the program, on an invented disk
 *  where any of them can fail. No setup is run. */
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const source = readFileSync("src-tauri/installer/hooks.nsh", "utf8").split(/\r?\n/);
const PROGRAM = "playprint.exe";
const OLD = `${PROGRAM}.old`;

const macro = (name) => {
  const from = source.indexOf(`!macro ${name}`);
  const lines = source.slice(from + 1, source.indexOf("!macroend", from));
  return lines
    .map((line) => line.trim())
    .filter((line) => line && !/^(;|Function|AllowSkipFiles)/.test(line));
};

/** `fails` says which steps do: "Rename playprint.exe.old". */
function setup(disk, fails = [], variables = { $UpdateMode: "1" }) {
  const pc = { disk: { ...disk }, ran: [], said: [], errors: false, variables };
  const words = (line) =>
    [...line.matchAll(/"([^"]*)"|(\S+)/g)].map(([, quoted, word]) =>
      (quoted ?? word)
        .replaceAll("${PROGRAM}", "$INSTDIR\\${MAINBINARYNAME}.exe")
        .replaceAll("$INSTDIR\\${MAINBINARYNAME}", "playprint"),
    );
  const holds = ([what, sign, value]) => {
    if (what === "${Errors}") return pc.errors;
    if (what === "${FileExists}") return sign in pc.disk;
    const is = (variables[what] ?? "") === value;
    if (sign === "=") return is;
    if (sign === "<>") return !is;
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
    for (const line of macro(name)) {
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
        case "FunctionEnd":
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
          break;
        case "MessageBox":
          pc.said.push(files[1]);
          break;
        case "Return":
          return true;
        case "Abort":
          return false;
        default:
          throw new Error(`Unknown step: ${step}`);
      }
    }
    return true;
  };
  // As in Tauri's template: the hook, the file, the other hook.
  if (run("NSIS_HOOK_PREINSTALL")) {
    pc.disk[PROGRAM] = fails.includes("File") ? "half" : "new";
    if (!fails.includes("File")) return run("NSIS_HOOK_POSTINSTALL"), pc;
  }
  run("NSIS_HOOK_PREFINISHPAGE");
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
