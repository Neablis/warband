#!/usr/bin/env node
// Which edits to the branch's lines of `sim` would no test catch?
//
//   node scripts/mutants.mjs <base>
//
// Runs cargo-mutants on the diff from where this branch left <base>, the working
// tree and untracked files included, and lists what was missed. Exit 0: nothing missed, or no change
// to `sim`. Exit 1: some were. Exit 2: it did not run, so nothing is known.
//
// cargo-mutants is a tool to install, not a dependency of the workspace.

import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";

const INSTALL = "cargo install cargo-mutants --version 27.1.0 --locked";

function stop(message) {
  console.error(`mutants: ${message}`);
  process.exit(2);
}

const base = process.argv[2];
if (!base || process.argv.length > 3) stop("usage: mutants.mjs <base>");

const git = (args, cwd) =>
  execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 1 << 28 });
let root;
let diff;
try {
  root = git(["rev-parse", "--show-toplevel"]).trim();
  const from = git(["merge-base", base, "HEAD"], root).trim();
  const flags = ["--no-ext-diff", "--no-color", "--src-prefix=a/", "--dst-prefix=b/"];
  diff = git(["diff", ...flags, from, "--", "crates/sim"], root);
  const untracked = git(["ls-files", "-z", "--others", "--exclude-standard", "--", "crates/sim"], root);
  for (const file of untracked.split("\0").filter(Boolean)) {
    // `diff --no-index` exits 1 when the files differ.
    const added = spawnSync("git", ["diff", "--no-index", ...flags, "--", "/dev/null", file], {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 1 << 28,
    });
    if (added.status !== 0 && added.status !== 1) throw new Error(`cannot diff ${file}`);
    diff += added.stdout;
  }
} catch {
  stop(`cannot diff against ${base}; is it a branch or sha here?`);
}
if (!/^\+\+\+ b\/crates\/sim\/.*\.rs$/m.test(diff)) {
  console.log(`mutants: no change to crates/sim since ${base}, nothing to test.`);
  process.exit(0);
}

const env = { ...process.env, PATH: `${process.env.PATH ?? ""}${delimiter}${join(homedir(), ".cargo", "bin")}` };
if (spawnSync("cargo", ["mutants", "--version"], { cwd: root, env, stdio: "ignore" }).status !== 0) {
  stop(`cargo-mutants is not installed: ${INSTALL}`);
}

// All under target/, which git ignores.
mkdirSync(join(root, "target"), { recursive: true });
writeFileSync(join(root, "target/mutants.diff"), diff);
const out = "target/mutants";
const args = ["mutants", "--in-diff", "target/mutants.diff", "-p", "sim", "--profile", "sim-test", "--output", out];
const run = spawnSync("cargo", args, { cwd: root, env, stdio: "inherit" });

// cargo-mutants: 0 all caught, 2 some missed, 3 some timed out.
if (run.status === 0) {
  console.log("mutants: every mutant was caught (or the diff holds nothing to mutate).");
  process.exit(0);
}
if (run.status !== 2 && run.status !== 3) stop(`cargo mutants exited ${run.status}; see its output above.`);
const list = (name) => {
  try {
    return readFileSync(join(root, out, "mutants.out", name), "utf8").split("\n").filter(Boolean);
  } catch {
    return [];
  }
};
const missed = list("missed.txt");
const timedOut = list("timeout.txt");
console.log(`mutants: ${missed.length} edit(s) no test caught, ${timedOut.length} timed out.`);
for (const line of [...missed, ...timedOut.map((t) => `timed out: ${t}`)]) console.log(`  ${line}`);
process.exit(1);
