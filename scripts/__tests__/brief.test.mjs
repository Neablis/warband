import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { makeRepo } from "../hooks/__tests__/fixture.mjs";

const BRIEF = new URL("../brief.mjs", import.meta.url).pathname;
const HOOK = new URL("../hooks/implementer-brief-check.mjs", import.meta.url).pathname;

// Parts 1 and 2 of the M3 plan, in the shape a real plan has.
const PLAN = `# Plan: M3, the instrument

## The parts

| Part | Theme |
|---|---|
| 1 | Process tools |

### Part 1: process tools (\`scripts/\`, \`.claude/\`, docs)

- \`scripts/brief.mjs <M> <part>\`: prints a brief.
- \`scripts/hooks/cargo-check-on-commit.mjs\`: use \`--profile ci\`.
- Red first: a brief with no plan entry is an error; a
  3,001-character report is refused.

### Part 2: faster fights, same fights (\`crates/sim/\`)

- Files: \`world.rs\`, \`driver.rs\`. \`World::step\` takes the buffer.
- Done: every hash is unchanged.

### Part 3: run many (\`apps/sandbox/\`)

Red first: a run does not stop the frame loop; the seed played gives
the batch's fight.

## Answers
`;

const git = (root, ...args) =>
  execFileSync("git", ["-c", "user.email=t@example.com", "-c", "user.name=T", ...args], { cwd: root, encoding: "utf8" });

function repo({ plan = PLAN, commit = true } = {}) {
  const root = makeRepo();
  const rel = "docs/plans/2026-12-30-m3-the-instrument.md";
  mkdirSync(dirname(join(root, rel)), { recursive: true });
  writeFileSync(join(root, rel), plan);
  if (commit) {
    git(root, "add", ".");
    git(root, "commit", "-q", "-m", "plan");
  }
  return { root, rel };
}

const brief = (root, ...args) => spawnSync(process.execPath, [BRIEF, ...args], { cwd: root, encoding: "utf8" });

const hook = (root, prompt) =>
  spawnSync(process.execPath, [HOOK], {
    input: JSON.stringify({ cwd: root, tool_input: { subagent_type: "phase-implementer", prompt } }),
    encoding: "utf8",
  });

test("the brief for a plan part passes implementer-brief-check", () => {
  const { root } = repo();
  const res = brief(root, "M3", "1");
  assert.equal(res.status, 0, res.stderr);
  const check = hook(root, res.stdout);
  assert.equal(check.status, 0, check.stderr);
  assert.match(res.stdout, /^Branch: claude\/m3-part1-process-tools$/m);
  assert.match(res.stdout, /^Files: .*scripts\/brief\.mjs, scripts\/hooks\/cargo-check-on-commit\.mjs/m);
  assert.match(res.stdout, /^Red first: a brief with no plan entry is an error; a 3,001-character report is refused\.$/m);
  assert.match(res.stdout, /^Done means: .*Part 1: process tools/m);
  assert.match(res.stdout, /^Base: main$/m);
});

test("a later part stacks on the part below it, and names no code as a file", () => {
  const { root } = repo();
  git(root, "branch", "claude/m3-part1-tools");
  const res = brief(root, "3", "2");
  assert.equal(res.status, 0, res.stderr);
  assert.match(res.stdout, /^Base: claude\/m3-part1-tools$/m);
  assert.match(res.stdout, /^Files: crates\/sim, world\.rs, driver\.rs$/m);
});

test("a part whose only file is a directory still passes, and a wrapped paragraph is whole", () => {
  const { root } = repo();
  const res = brief(root, "M3", "3");
  assert.equal(res.status, 0, res.stderr);
  assert.match(res.stdout, /^Red first: a run does not stop the frame loop; the seed played gives the batch's fight\.$/m);
  const check = hook(root, res.stdout);
  assert.equal(check.status, 0, check.stderr);
});

test("a part with no plan entry is an error, and prints no brief", () => {
  const { root } = repo();
  for (const args of [["M3", "9"], ["M7", "1"]]) {
    const res = brief(root, ...args);
    assert.equal(res.status, 1, res.stdout);
    assert.equal(res.stdout, "");
    assert.match(res.stderr, args[0] === "M7" ? /no plan for M7/ : /no "### Part 9:" section/);
  }
});

test("--plan reads a plan from a ref the working tree does not have", () => {
  const { root, rel } = repo();
  git(root, "branch", "planning");
  git(root, "rm", "-q", rel);
  git(root, "commit", "-q", "-m", "gone");
  assert.equal(brief(root, "M3", "1").status, 1);
  const res = brief(root, "M3", "1", "--plan", `planning:${rel}`);
  assert.equal(res.status, 0, res.stderr);
  assert.match(res.stdout, new RegExp(`git show planning:${rel}`));
});

test("--fix gives Head and Findings, and a part that exists is refused without it", () => {
  const { root } = repo();
  git(root, "branch", "claude/m3-part1-process-tools");
  const sha = git(root, "rev-parse", "HEAD").trim();
  const plain = brief(root, "M3", "1");
  assert.equal(plain.status, 1, plain.stdout);
  assert.match(plain.stderr, /--fix/);
  writeFileSync(join(root, "review.md"), "findings\n");
  const res = brief(root, "M3", "1", "--fix", "review.md");
  assert.equal(res.status, 0, res.stderr);
  assert.match(res.stdout, new RegExp(`^Head: ${sha}$`, "m"));
  assert.match(res.stdout, /^Findings: .*review\.md$/m);
  const check = hook(root, res.stdout);
  assert.equal(check.status, 0, check.stderr);
  assert.equal(brief(root, "M3", "1", "--fix", "missing.md").status, 1);
});

test("--base stacks part 1 of a milestone on the one below it", () => {
  const { root } = repo();
  const res = brief(root, "M3", "1", "--base", "claude/m2-part4-top");
  assert.equal(res.status, 0, res.stderr);
  assert.match(res.stdout, /^Base: claude\/m2-part4-top$/m);
  assert.match(res.stdout, /draft PR on claude\/m2-part4-top is open/);
});

test("a --plan for another milestone is refused", () => {
  const { root, rel } = repo();
  const res = brief(root, "M4", "1", "--plan", rel);
  assert.equal(res.status, 1, res.stdout);
  assert.equal(res.stdout, "");
  assert.match(res.stderr, /not a plan for M4/);
});
