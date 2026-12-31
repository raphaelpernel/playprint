import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { makeLatest, notesOf, problemsOf, setupAddress } from "./latest.mjs";
import { signedVersion } from "./minisign.mjs";

// Signed with a key of the tests, whose private half no longer exists.
const fixture = (name) => readFileSync(`src-tauri/src/update/fixtures/${name}`);
const setup = fixture("setup.bin");
const publicKey = fixture("ours.pub").toString();
const signature = fixture("signed-9.1.0.sig").toString();

const good = () => ({
  latest: makeLatest({
    version: "9.1.0",
    notes: "# Nouveautés\n\n- Un\n* Deux\n",
    signature,
    url: setupAddress("9.1.0"),
    date: "2026-12-31T00:00:00.000Z",
  }),
  setup,
  version: "9.1.0",
  publicKey,
  url: setupAddress("9.1.0"),
});

test("a signature is only good for its file, its key and its comment", () => {
  expect(signedVersion(setup, signature, publicKey)).toBe("9.1.0");
  const refused = (file, sign) => () => signedVersion(file, sign, publicKey);
  expect(refused(Buffer.concat([setup, Buffer.from("!")]), signature)).toThrow("this file");
  expect(refused(setup, fixture("other-key.sig").toString())).toThrow("another key");
  expect(refused(setup, fixture("no-version.sig").toString())).toThrow("no version");
  expect(refused(setup, "")).toThrow("cannot be read");
  const later = Buffer.from(signature, "base64").toString().replace("9.1.0", "9.2.0");
  expect(refused(setup, Buffer.from(later).toString("base64"))).toThrow("was changed");
});

test("the notes are one line each, without formatting", () => {
  expect(notesOf("# Nouveautés\r\n\r\n- Un\n* Deux\n")).toEqual(["Nouveautés", "Un", "Deux"]);
  expect(good().latest.notes).toBe("- Nouveautés\n- Un\n- Deux");
});

test("a release that players could not install is refused before it is out", () => {
  expect(problemsOf(good())).toEqual([]);
  const wrong = (change) => {
    const release = good();
    change(release);
    return problemsOf(release).join(" ");
  };
  expect(wrong((one) => (one.latest.version = "9.0.0"))).toContain("announces 9.0.0");
  expect(wrong((one) => (one.latest.platforms = {}))).toContain("no windows-x86_64");
  expect(wrong((one) => (one.latest.notes = ""))).toContain("notes are empty");
  expect(wrong((one) => (one.setup = Buffer.from("autre")))).toContain("this file");
  expect(wrong((one) => (one.version = "9.2.0"))).toContain("signed as 9.1.0");
  expect(wrong((one) => (one.version = "9.1.0-rc.1"))).toContain("not a plain version");
  expect(
    wrong((one) => (one.latest.platforms["windows-x86_64"].url = "https://example.org/a.exe")),
  ).toContain("must be https://github.com/raphaelpernel/playprint/releases/download/v9.1.0/");
});
