/** `latest.json`: what Playprint reads to know that a new version exists. */
import { signedVersion } from "./minisign.mjs";

const RELEASES = "https://github.com/raphaelpernel/playprint/releases/download";
const PLATFORM = "windows-x86_64";
/** As in `update/mod.rs`: what is after is not shown. */
const MAX_NOTES = 6;
const MAX_NOTE = 160;

export const setupName = (product, version) => `${product}_${version}_x64-setup.exe`;

export const setupAddress = (version, root = `${RELEASES}/v${version}`) =>
  `${root}/${setupName("Playprint", version)}`;

export const notesOf = (text) =>
  text
    .split(/\r?\n/)
    .map((line) => line.replace(/^[-*#\s]+/, "").trim())
    .filter(Boolean);

export const makeLatest = ({ version, notes, signature, url, date }) => ({
  version,
  notes: notesOf(notes)
    .map((note) => `- ${note}`)
    .join("\n"),
  pub_date: date,
  platforms: { [PLATFORM]: { signature: signature.trim(), url } },
});

/** Everything that would make players see nothing, or a refusal. */
export function problemsOf({ latest, setup, version, publicKey, url }) {
  const problems = [];
  const entry = latest.platforms?.[PLATFORM];
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    problems.push(`${version} is not a plain version: nobody would get it.`);
  }
  if (latest.version !== version) {
    problems.push(`latest.json announces ${latest.version}, this is ${version}.`);
  }
  if (!entry) return [...problems, `latest.json has no ${PLATFORM} entry.`];
  if (entry.url !== url) problems.push(`The address of the setup must be ${url}`);
  try {
    const signed = signedVersion(setup, entry.signature, publicKey);
    if (signed !== version) problems.push(`The setup was signed as ${signed}.`);
  } catch (error) {
    problems.push(error.message);
  }
  const notes = notesOf(latest.notes ?? "");
  if (notes.length === 0) problems.push("The notes are empty.");
  if (notes.length > MAX_NOTES) problems.push(`More than ${MAX_NOTES} notes.`);
  for (const note of notes) {
    if ([...note].length > MAX_NOTE) problems.push(`Too long a note: ${note}`);
  }
  return problems;
}
