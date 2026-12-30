import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { makeRepo } from "./fixture.mjs";

const HOOK = new URL("../cargo-check-on-commit.mjs", import.meta.url).pathname;

/** A repo with `files` staged, and a fake cargo that logs its calls and fails on `failOn`. */
function setup(files, failOn = "nothing") {
  const root = makeRepo();
  const put = (rel, text) => {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  };
  put("Cargo.toml", "[workspace]\n");
  put("crates/view/Cargo.toml", '[package]\nname = "view"\n');
  for (const f of files) if (!existsSync(join(root, f))) put(f, "fn main() {}\n");
  execFileSync("git", ["add", ...files], { cwd: root });
  const bin = join(root, ".git", "bin");
  mkdirSync(bin);
  const log = join(bin, "log");
  writeFileSync(join(bin, "cargo"), `#!/bin/sh\necho "$@" >> "${log}"\ncase "$1" in ${failOn}) echo "error[E0308]" >&2; exit 101;; esac\n`);
  chmodSync(join(bin, "cargo"), 0o755);
  return { root, bin, calls: () => (existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : []) };
}

const commit = ({ root, bin }, command = "git commit -m x") =>
  spawnSync(process.execPath, [HOOK], {
    input: JSON.stringify({ cwd: root, tool_input: { command } }),
    encoding: "utf8",
    env: { ...process.env, PATH: `${bin}:${process.env.PATH}` },
  });

test("a compile error blocks the commit and shows the error", () => {
  const repo = setup(["crates/view/src/lib.rs"], "check");
  const res = commit(repo);
  assert.equal(res.status, 2);
  assert.match(res.stderr, /error\[E0308\]/);
  assert.match(repo.calls().at(-1), /^check --profile ci --quiet --tests -p view$/);
});

test("a formatting failure blocks it too", () => {
  assert.equal(commit(setup(["crates/view/src/lib.rs"], "fmt")).status, 2);
});

test("a sim change checks the whole workspace", () => {
  const repo = setup(["crates/sim/src/lib.rs"]);
  assert.equal(commit(repo).status, 0);
  assert.match(repo.calls().at(-1), /--workspace$/);
});

test("a commit with no Rust in it, and a command that is not a commit, never call cargo", () => {
  const docs = setup(["docs/a.md"], "*");
  assert.equal(commit(docs).status, 0);
  const rust = setup(["crates/view/src/lib.rs"], "*");
  assert.equal(commit(rust, "echo 'git commit'").status, 0);
  assert.deepEqual([...docs.calls(), ...rust.calls()], []);
});
