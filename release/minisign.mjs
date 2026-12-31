/** Checks a signature made by `tauri signer`, with the public key only. The same
 *  checks as the updater: the file, then the comment that holds the version. */
import { createHash, createPublicKey, verify } from "node:crypto";

/** Ed25519 keys as Node wants them: 12 fixed bytes, then the 32 of the key. */
const SPKI = Buffer.from("302a300506032b6570032100", "hex");
const COMMENT = "trusted comment: ";

const linesOf = (text) =>
  Buffer.from(text.trim(), "base64").toString("utf8").split(/\r?\n/);

function keyOf(publicKey) {
  const bytes = Buffer.from(linesOf(publicKey)[1] ?? "", "base64");
  if (bytes.length !== 42) throw new Error("The public key cannot be read.");
  return {
    id: bytes.subarray(2, 10),
    key: createPublicKey({
      key: Buffer.concat([SPKI, bytes.subarray(10)]),
      format: "der",
      type: "spki",
    }),
  };
}

/** The version that was signed with the file. Throws when anything is wrong. */
export function signedVersion(file, signature, publicKey) {
  const { id, key } = keyOf(publicKey);
  const [, first = "", comment = "", second = ""] = linesOf(signature);
  const bytes = Buffer.from(first, "base64");
  if (bytes.length !== 74 || !comment.startsWith(COMMENT)) {
    throw new Error("The signature cannot be read.");
  }
  if (!bytes.subarray(2, 10).equals(id)) throw new Error("Signed with another key.");
  const mark = bytes.subarray(10);
  // "ED": what is signed is the BLAKE2b hash of the file.
  const digest = createHash("blake2b512").update(file).digest();
  if (bytes.toString("latin1", 0, 2) !== "ED" || !verify(null, digest, key, mark)) {
    throw new Error("The signature is not the one of this file.");
  }
  const said = comment.slice(COMMENT.length);
  const whole = Buffer.concat([mark, Buffer.from(said, "utf8")]);
  if (!verify(null, whole, key, Buffer.from(second, "base64"))) {
    throw new Error("The comment of the signature was changed.");
  }
  const version = said.split("\t").find((part) => part.startsWith("version:"));
  if (!version) throw new Error("The signature holds no version.");
  return version.slice("version:".length);
}
