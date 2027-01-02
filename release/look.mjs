/** Looks into a setup without running it: our images, our words, nothing of this PC. Every setup that leaves this PC goes through it.
 *
 *  node release/look.mjs <setup.exe> */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { FOLDER, SIZES } from "./images.mjs";
import { tracesProblems } from "./traces.mjs";
import { unpack } from "./unpack.mjs";

/** "vous", or a verb said to it. */
export const formalIn = (text) =>
  /(?<!\p{L})(vous|votre|vos|veuillez)(?!\p{L})|(?<!\p{L})(?!chez|assez|nez)\p{L}{2,}ez(?!\p{L})/iu.test(text);

const STUB = Buffer.from("NullsoftInst");
/** What NSIS writes in 16 bits, whatever the byte it starts on. */
const sentences = (content) =>
  [content, content.subarray(1)].flatMap(
    (bytes) => bytes.toString("utf16le", 0, bytes.length & ~1).match(/[\x20-\u024f\u2018-\u201d\r\n\t]{4,}/g) ?? [],
  );

/** The name in the properties of the file, which Windows shows too. */
export function productOf(setup) {
  const name = Buffer.from("ProductName\0", "utf16le");
  const at = setup.indexOf(name);
  const said = at < 0 ? "" : setup.toString("utf16le", at + name.length, at + name.length + 128);
  return said.replace(/^\0+/, "").split("\0")[0].trim();
}
const [REAL, TEST] = ["Playprint", "Playprint Test"];
/** What ties a setup of the tests to the folder of its pass: see REFUSE_OUTSIDE_PASS. */
const OF_PASS = Buffer.from("PLAYPRINT_TEST_FOLDER", "utf16le");

const SAID = ["Installer par-dessus (conseillé)", "C'est prêt", "Laisse-le tel quel", "Encore un instant."];
const SAID_LAST = ["Effacer aussi tes heures et tes réglages (définitif)", "Rien n'est effacé sans ton accord."];

/** Everything wrong in what the player sees, and in what tells who built it. */
export function lookProblems(setup, content = unpack(setup)) {
  const problems = tracesProblems(setup, content);
  const product = productOf(setup);
  const isTied = content.includes(OF_PASS);
  if (product !== REAL && product !== TEST) {
    problems.push(`The setup is neither the real Playprint nor the one of the tests: ${product || "it does not say"}.`);
  } else if (product === REAL && isTied) {
    problems.push("The real setup refuses the folders that the player chooses: it holds the limit of the tests.");
  } else if (product === TEST && !isTied) {
    problems.push(`The setup of ${product} may write outside of the folder of a pass.`);
  }
  // The uninstaller is a setup of its own, packed once more inside.
  const at = content.indexOf(STUB);
  if (at < 0) return [...problems, "The setup holds no uninstaller."];
  const last = unpack(content.subarray(at - 4));
  problems.push(...tracesProblems(Buffer.alloc(0), last));
  const check = (name, where, images, said) => {
    for (const image of images) {
      if (!where.includes(readFileSync(join(FOLDER, image)))) problems.push(`${name} does not hold ${image}.`);
    }
    const all = sentences(where);
    for (const one of said) if (!all.some((text) => text.includes(one))) problems.push(`${name} does not say « ${one} ».`);
    for (const text of new Set(all.filter(formalIn))) problems.push(`${name} says « vous »: ${text.trim().slice(0, 80)}`);
    if (all.some((text) => text.includes("Nullsoft Install System"))) problems.push(`${name} shows the name of NSIS.`);
  };
  check("The setup", content, Object.keys(SIZES), SAID);
  check("The uninstaller", last, Object.keys(SIZES).filter((name) => name.startsWith("header")), SAID_LAST);
  return problems;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const setup = process.argv[2];
  if (!setup) {
    console.error("Which setup?");
    process.exit(1);
  }
  const problems = lookProblems(readFileSync(setup));
  if (problems.length > 0) {
    console.error(`Do not share:\n- ${problems.join("\n- ")}`);
    process.exit(1);
  }
  console.log("Our images and our words, and nothing of this PC in this setup.");
}
