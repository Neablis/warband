import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { WORKSPACE_BUDGET_MINUTES, budgetReport, classify, includedByRust, isProse, verdict } from "../ci-gate.mjs";

const answers = (paths, included) => classify(paths, included);
const NOTHING = { scripts: false, rust: false, deps: false };
const SCRIPTS = { scripts: true, rust: false, deps: false };
const BUILD = { scripts: true, rust: true, deps: false };

const needs = (outputs, results) => ({
  changes: { result: "success", outputs },
  ...Object.fromEntries(Object.entries(results).map(([name, result]) => [name, { result, outputs: {} }])),
});
const ALL_PASS = { scripts: "success", sim: "success", workspace: "success", deny: "success" };
const ALL_SKIPPED = { scripts: "skipped", sim: "skipped", workspace: "skipped", deny: "skipped" };
const YES = { scripts: "true", rust: "true", deps: "true" };
const NO = { scripts: "false", rust: "false", deps: "false" };

test("prose runs nothing, markdown inside crates and apps included", () => {
  const paths = ["docs/STATUS.md", ".agents/x/SKILL.md", ".claude/settings.json", "AGENTS.md",
    ".github/PULL_REQUEST_TEMPLATE.md", "crates/sim/README.md", "apps/sandbox/docs/notes.md"];
  for (const path of paths) assert.equal(isProse(path), true, path);
  assert.deepEqual(answers(paths), NOTHING);
});

test("a change to the process scripts runs only the scripts job", () => {
  assert.deepEqual(answers(["scripts/lint.mjs", "scripts/__tests__/ci-gate.test.mjs", "scripts/hooks/lib/shell.mjs", "docs/a.md"]), SCRIPTS);
});

test("content, the workflow, the gate, the setup script and unknown paths run everything", () => {
  for (const path of ["content/tuning.ron", "content/README.md", "crates/sim/src/x.rs", "rust-toolchain.toml", "clippy.toml",
    ".github/workflows/cache.yml", ".github/actions/rust-build/action.yml", ".github/dependabot.yml",
    "scripts/ci-gate.mjs", "scripts/setup.sh", "something/new.txt", ".gitignore"]) {
    assert.deepEqual(answers([path]), BUILD, path);
  }
});

test("one code path among prose and scripts still builds", () => {
  assert.deepEqual(answers(["docs/a.md", "scripts/lint.mjs", "crates/sim/src/x.rs"]), BUILD);
});

test("the lockfile, a manifest or deny.toml also asks for the dependency check", () => {
  for (const path of ["Cargo.lock", "Cargo.toml", "crates/sim/Cargo.toml", "deny.toml"]) {
    assert.deepEqual(answers([path]), { scripts: true, rust: true, deps: true }, path);
  }
});

function rustRoot(path, source) {
  const root = mkdtempSync(join(tmpdir(), "gate-"));
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), source);
  return root;
}

test("a file that Rust includes is code, wherever it lives and whatever it is called", () => {
  const included = includedByRust(rustRoot("crates/sim/src/lib.rs",
    '#![doc = include_str!("../README.md")]\nconst A: &str = include_str!(\n    "../../../docs/rules.md",\n);\n' +
    'const B: &[u8] = include_bytes!("../../../docs/data/rules.ron");\n'));
  assert.deepEqual([...included].sort(), ["crates/sim/README.md", "docs/data/rules.ron", "docs/rules.md"]);
  for (const path of included) assert.deepEqual(answers([path], included), BUILD, path);
  assert.deepEqual(answers(["crates/view/README.md", "docs/data/other.ron"], included), NOTHING);
});

test("an include whose path cannot be read makes all prose code", () => {
  const included = includedByRust(rustRoot("apps/a/src/main.rs",
    'const A: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/", "rules.ron"));\n'));
  for (const path of ["docs/a.md", "docs/data/rules.ron", ".claude/x.json"]) {
    assert.deepEqual(answers([path], included), BUILD, path);
  }
});

test("an include of generated code cannot reach the prose", () => {
  const included = includedByRust(rustRoot("apps/a/src/main.rs", 'include!(concat!(env!("OUT_DIR"), "/table.rs"));\n'));
  assert.deepEqual(answers(["docs/a.md"], included), NOTHING);
});

test("a change to the workflow that holds the dependency check runs it", () => {
  assert.deepEqual(answers([".github/workflows/ci.yml"]), { scripts: true, rust: true, deps: true });
});

test("passes when every job that was asked for succeeded", () => {
  assert.equal(verdict(needs(YES, ALL_PASS)).ok, true);
  assert.equal(verdict(needs(NO, ALL_SKIPPED)).ok, true);
  assert.equal(verdict(needs({ scripts: "true", rust: "false", deps: "false" }, { ...ALL_SKIPPED, scripts: "success" })).ok, true);
});

test("a job that should have run and was skipped is a no", () => {
  for (const job of Object.keys(ALL_PASS)) {
    for (const result of ["skipped", "cancelled", "failure"]) {
      const got = verdict(needs(YES, { ...ALL_PASS, [job]: result }));
      assert.deepEqual(got, { ok: false, reason: `not passed: ${job}=${result}` });
    }
  }
});

test("a job that was not asked for may be skipped, never failed", () => {
  assert.equal(verdict(needs(NO, { ...ALL_SKIPPED, workspace: "failure" })).ok, false);
});

test("a job the gate does not know must succeed, and a known one cannot go missing", () => {
  assert.equal(verdict(needs(NO, { ...ALL_SKIPPED, extra: "skipped" })).ok, false);
  const { deny, ...without } = ALL_PASS;
  assert.equal(verdict(needs(YES, without)).ok, false);
});

test("no answer from changes is a no", () => {
  assert.equal(verdict({ ...needs(NO, ALL_SKIPPED), changes: { result: "failure", outputs: {} } }).ok, false);
  assert.equal(verdict(needs({ scripts: "false", rust: "false" }, ALL_SKIPPED)).ok, false);
  assert.equal(verdict({}).ok, false);
});

test("the workspace budget warns above it and only above it", () => {
  assert.equal(WORKSPACE_BUDGET_MINUTES, 15);
  const under = budgetReport(15 * 60);
  assert.equal(under.over, false);
  assert.match(under.line, /15m00s.*budget 15 min/);
  assert.equal(budgetReport(15 * 60 + 1).over, true);
});
