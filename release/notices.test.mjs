/** Fails when what is shipped from others is not named, with its version, in the notices
 *  of the app: a new or updated dependency needs its notice there. */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const notices = readFileSync("public/licences/Third-party-notices.txt", "utf8");
/** The list alone: a line elsewhere, as the address of a source, does not count. */
function inventory(text) {
  const from = text.indexOf("\nWhat is compiled into Playprint");
  const to = text.indexOf("\nThe texts follow", from);
  if (from < 0 || to < 0) throw new Error("The notices have lost the lines around their list");
  return new Set(text.slice(from, to).match(/^- \S+ \S+(?=: )/gm));
}
const missing = (shipped, text = notices) => {
  const listed = inventory(text);
  return [...new Set(shipped)].filter((one) => !listed.has(`- ${one}`));
};

/** What the page needs to run, followed through the lock file. Peers that only carry
 *  types are not in it. */
function npm() {
  const { packages } = JSON.parse(readFileSync("package-lock.json", "utf8"));
  const found = new Map();
  const follow = (from, names) => {
    for (const name of Object.keys(names ?? {})) {
      let at = from;
      while (at && !packages[`${at}/node_modules/${name}`]) at = at.slice(0, Math.max(at.lastIndexOf("/node_modules/"), 0));
      const key = at ? `${at}/node_modules/${name}` : `node_modules/${name}`;
      if (found.has(key)) continue;
      found.set(key, `${name} ${packages[key].version}`);
      follow(key, packages[key].dependencies);
    }
  };
  follow("", packages[""].dependencies);
  return [...found.values()];
}

/** What is compiled into the app for Windows: neither tools of the build nor tests.
 *  `cargo tree`, since `cargo metadata` adds what only the features of the tests ask. */
function rust() {
  const args = "tree --locked -p playprint -e normal,no-proc-macro --target x86_64-pc-windows-msvc --prefix none -f {p}";
  const said = execFileSync("cargo", args.split(" "), { encoding: "utf8" });
  // "name v1.2.3", then sometimes a path or "(*)". Ours are not from others.
  return [...said.matchAll(/^(?!playprint)(\S+) v(\S+)/gm)].map(([, name, version]) => `${name} ${version}`);
}

test("every npm package in the page has its notice", () => {
  expect(npm()).toContain("scheduler " + JSON.parse(readFileSync("node_modules/scheduler/package.json")).version);
  expect(missing(npm())).toEqual([]);
});

test("every Rust package in the app has its notice", { timeout: 120_000 }, () => {
  const shipped = rust();
  expect(shipped.length).toBeGreaterThan(100);
  expect(missing(shipped)).toEqual([]);
});

test("only the list counts, not what is written around it", () => {
  const [, version] = notices.match(/^- cssparser (\S+): MPL-2\.0$/m);
  const old = notices.replace(`- cssparser ${version}: MPL-2.0`, "- cssparser 0.0.0: MPL-2.0");
  expect(old).toContain(`- cssparser ${version}: https://`);
  expect(missing([`cssparser ${version}`], old)).toEqual([`cssparser ${version}`]);
  expect(() => inventory(notices.replace("The texts follow", ""))).toThrow();
});
