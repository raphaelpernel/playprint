/** Looks for the PC that built a setup in everything the setup holds. Every setup
 *  that leaves this PC goes through it. Says how many, never what.
 *
 *  node release/traces.mjs <setup.exe> */
import { readFileSync } from "node:fs";
import { homedir, userInfo } from "node:os";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { unpack } from "./unpack.mjs";

export const thisPc = () => ({
  user: userInfo().username,
  profile: homedir(),
  workspace: resolve("."),
});

const isLetter = (code) =>
  (code >= 48 && code <= 57) || (code >= 97 && code <= 122) || code === 95 || code >= 128;

/** The name alone, and not the beginning of a longer word: the address of this
 *  repository may start like it. */
function countWord(text, word) {
  let count = 0;
  for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + 1)) {
    const [before, after] = [text.charCodeAt(at - 1), text.charCodeAt(at + word.length)];
    if (!isLetter(before) && !isLetter(after)) count++;
  }
  return count;
}

/** `C:\a\b`, `C:/a/b` and `C:\\a\\b` are the same folder. */
const spellings = (path) => {
  const parts = path.toLowerCase().split(/[\\/]+/);
  return ["\\", "/", "\\\\"].map((between) => parts.join(between));
};

/** How many times each is there, whatever the case, in 8 or 16 bits. */
export function tracesIn(content, { user, profile, workspace }) {
  const counts = { user: 0, profile: 0, workspace: 0 };
  // 16 bits may start on an odd byte. UTF-8 and the Windows page only differ in
  // what is not ASCII: both are looked for.
  const texts = [
    ["latin1", content, (word) => [word, Buffer.from(word).toString("latin1")]],
    ["utf16le", content, (word) => [word]],
    ["utf16le", content.subarray(1), (word) => [word]],
  ];
  for (const [encoding, bytes, written] of texts) {
    const even = encoding === "latin1" ? bytes : bytes.subarray(0, bytes.length & ~1);
    // A string of Node has a limit: in parts that overlap.
    const [part, overlap] = [64 << 20, 2_048];
    for (let from = 0; from < even.length; from += part) {
      const text = even.toString(encoding, from, from + part + overlap).toLowerCase();
      const each = (word) => new Set(written(word).map((one) => one.toLowerCase()));
      for (const word of each(user)) counts.user += countWord(text, word);
      for (const [name, path] of Object.entries({ profile, workspace })) {
        for (const spelled of spellings(path)) {
          for (const word of each(spelled)) counts[name] += text.split(word).length - 1;
        }
      }
    }
  }
  return counts;
}

/** Everything that would tell who built it, in words that can be shown. */
export function tracesProblems(setup, content = unpack(setup), pc = thisPc()) {
  // Around the block too: the program that unpacks, and its version.
  const parts = [setup, content].map((content) => tracesIn(content, pc));
  const names = {
    user: "the Windows user name",
    profile: "the user profile",
    workspace: "the folder of the project",
  };
  return Object.entries(names).flatMap(([name, said]) => {
    const count = parts.reduce((sum, part) => sum + part[name], 0);
    return count > 0 ? [`The setup holds ${said}, ${count} times.`] : [];
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const setup = process.argv[2];
  if (!setup) {
    console.error("Which setup?");
    process.exit(1);
  }
  const problems = tracesProblems(readFileSync(setup));
  if (problems.length > 0) {
    console.error(`Do not share:\n- ${problems.join("\n- ")}`);
    process.exit(1);
  }
  console.log("Nothing of this PC in this setup.");
}
