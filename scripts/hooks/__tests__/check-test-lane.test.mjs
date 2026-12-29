import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { makeRepo, runHook } from "./fixture.mjs";

const root = makeRepo();
writeFileSync(join(root, "Cargo.toml"), '[workspace]\nmembers = ["crates/*"]\n');
mkdirSync(join(root, "crates/sim"), { recursive: true });
writeFileSync(join(root, "crates/sim/Cargo.toml"), '[package]\nname = "sim"\n');

const run = (command, cwd = root) => runHook("check-test-lane.mjs", { cwd, tool_input: { command } });

test("a whole-workspace test or clippy is refused, and the message names the narrow form", () => {
  for (const c of ["cargo test", "cargo test --workspace --release", "git status && cargo clippy --all", "cargo +nightly test", "cargo test -- -p"]) {
    const res = run(c);
    assert.equal(res.status, 2, c);
    assert.match(res.stderr, /cargo test -p sim/, c);
  }
});

test("a scoped run, a run inside one crate, other cargo commands and the override pass", () => {
  for (const c of ["cargo test -p sim", "cargo test --package=view feel", "cargo run -p sandbox", "FULL_SUITE=1 cargo test --workspace", "git commit -m 'cargo test --workspace'"]) {
    assert.equal(run(c).status, 0, c);
  }
  assert.equal(run("cargo test", join(root, "crates/sim")).status, 0);
});
