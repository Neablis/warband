import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { makeRepo } from "../hooks/__tests__/fixture.mjs";

const MUTANTS = new URL("../mutants.mjs", import.meta.url).pathname;

const git = (root, ...args) =>
  execFileSync("git", ["-c", "user.email=t@example.com", "-c", "user.name=T", ...args], { cwd: root });

/** A repo whose branch changed `changed` since `base`, and a fake cargo. */
function setup(changed, { installed = true, exit = 0, missed = "" } = {}) {
  const root = makeRepo();
  const put = (rel, text) => {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  };
  put("crates/sim/src/lib.rs", "fn a() {}\n");
  put("docs/a.md", "a\n");
  git(root, "add", ".");
  git(root, "commit", "-q", "-m", "base");
  git(root, "branch", "base");
  put(changed, "fn b() {}\n");
  git(root, "add", ".");
  git(root, "commit", "-q", "-m", "change");
  const bin = join(root, ".git", "bin");
  mkdirSync(bin);
  const log = join(bin, "log");
  writeFileSync(
    join(bin, "cargo"),
    `#!/bin/sh
echo "$@" >> "${log}"
[ "$2" = --version ] && exit ${installed ? 0 : 101}
mkdir -p target/mutants/mutants.out
printf '%s' '${missed}' > target/mutants/mutants.out/missed.txt
exit ${exit}
`,
  );
  chmodSync(join(bin, "cargo"), 0o755);
  const run = () =>
    spawnSync(process.execPath, [MUTANTS, "base"], {
      cwd: root,
      encoding: "utf8",
      env: { ...process.env, PATH: `${bin}:${process.env.PATH}` },
    });
  return { root, run, calls: () => (existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : []) };
}

test("a diff with no sim change says so, exits 0 and needs no tool", () => {
  const repo = setup("docs/a.md", { installed: false });
  const res = repo.run();
  assert.equal(res.status, 0, res.stderr);
  assert.match(res.stdout, /no change to crates\/sim/);
  assert.deepEqual(repo.calls(), []);
});

test("it is limited to the branch's diff, in the sim-test profile, and lists what was missed", () => {
  const repo = setup("crates/sim/src/lib.rs", { exit: 2, missed: "crates/sim/src/lib.rs:1:1: replace a with ()\n" });
  const res = repo.run();
  assert.equal(res.status, 1, res.stderr);
  assert.match(res.stdout, /replace a with \(\)/);
  assert.match(repo.calls().at(-1), /^mutants --in-diff target\/mutants\.diff -p sim --profile sim-test --output target\/mutants$/);
  assert.match(readFileSync(join(repo.root, "target/mutants.diff"), "utf8"), /^\+fn b\(\) \{\}$/m);
});

test("all caught exits 0; a run that failed is never reported as all caught", () => {
  const ok = setup("crates/sim/src/lib.rs").run();
  assert.equal(ok.status, 0, ok.stderr);
  assert.match(ok.stdout, /every mutant was caught/);
  const broken = setup("crates/sim/src/lib.rs", { exit: 4 }).run();
  assert.equal(broken.status, 2);
  assert.doesNotMatch(broken.stdout, /caught/);
  assert.match(broken.stderr, /exited 4/);
});

test("without the tool it says how to install it", () => {
  const res = setup("crates/sim/src/lib.rs", { installed: false }).run();
  assert.equal(res.status, 2);
  assert.match(res.stderr, /cargo install cargo-mutants/);
});

test("a new sim file that is not yet added is in the diff that gets mutated", () => {
  const repo = setup("docs/a.md");
  writeFileSync(join(repo.root, "crates/sim/src/new.rs"), "fn c() {}\n");
  const res = repo.run();
  assert.equal(res.status, 0, res.stderr);
  assert.doesNotMatch(res.stdout, /no change to crates\/sim/);
  const diff = readFileSync(join(repo.root, "target/mutants.diff"), "utf8");
  assert.match(diff, /^\+\+\+ b\/crates\/sim\/src\/new\.rs$/m);
  assert.match(diff, /^\+fn c\(\) \{\}$/m);
});
