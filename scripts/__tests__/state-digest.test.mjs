import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIGEST = join(HERE, "..", "state-digest.mjs");
const REPO = join(HERE, "..", "..");

// The digest's whole value proposition is that it is small.
const MAX_LINES = 80;
const MAX_TOKENS = 2500;

function runDigest(args = [], { cwd = REPO, env } = {}) {
  const result = spawnSync(process.execPath, [DIGEST, ...args], {
    cwd,
    encoding: "utf8",
    env: env ?? process.env,
  });
  return { status: result.status, stdout: result.stdout ?? "", stderr: result.stderr ?? "" };
}

/**
 * A repo root with just enough of the four state sources to be parseable, so
 * the parse assertions below are about known input rather than about whatever
 * the real docs happen to say today.
 */
function makeFixture(overrides = {}) {
  const dir = mkdtempSync(join(tmpdir(), "wb-state-digest-"));
  const files = {
    "docs/milestones/README.md": [
      "# Milestones",
      "",
      "| # | Name | Scope |",
      "|---|---|---|",
      "| M42 | The answer | Everything |",
      "",
      "Current milestone: **M42 — The answer**",
      "",
    ].join("\n"),
    "docs/milestones/M42-the-answer.md": [
      "# M42 — The answer",
      "",
      "## Scope",
      "",
      "- [x] not a gate box, wrong section",
      "",
      "## Exit gate",
      "",
      "- [x] The first thing works end to end",
      "- [ ] The second thing works end to end",
      "- [ ] ~~The third thing~~ — struck out of scope 2026-09-01",
      "",
      "## Deliberately not here",
      "",
      "- [ ] not a gate box either",
      "",
    ].join("\n"),
    "TODO.md": [
      "# TODO",
      "",
      "- [x] **M41 The question** → done",
      "- [ ] **M42 The answer** ← **current milestone** — placed 2026-09-01 by",
      "      Mitchell, with a long trailing sentence nobody needs in a digest.",
      "- [ ] **M43 Later** → not started",
      "",
    ].join("\n"),
    "docs/STATUS.md": [
      "# STATUS",
      "",
      "Preamble nobody needs.",
      "",
      "## Where the work is right now",
      "",
      "**M42 is landing, 2026-09-02.** One PR is open and green.",
      "",
      "| PR | State |",
      "|---|---|",
      "| #1 | open |",
      "",
      "A fresh session must not miss:",
      "",
      "The migration is not applied by merging.",
      "",
      "## Something else entirely",
      "",
      "Not part of the leading block.",
      "",
    ].join("\n"),
    "docs/known-issues/open/KI-007-a-thing-is-broken.md": [
      "### KI-7 — A thing is broken in a way worth writing down",
      "",
      "- **Severity:** annoying",
      "- A long body that must never appear in the digest: xyzzy-body-marker.",
      "",
    ].join("\n"),
    "docs/known-issues/open/KI-008-another-thing.md": ["### KI-8 — Another thing", ""].join("\n"),
    "docs/known-issues/open/README.md": "# not a KI\n",
    ...overrides,
  };
  for (const [name, source] of Object.entries(files)) {
    if (source === null) continue;
    const path = join(dir, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, source);
  }
  return dir;
}

/** A PATH holding only the stub commands given, so `gh`/`git` can be removed. */
function makeBin(stubs) {
  const dir = mkdtempSync(join(tmpdir(), "wb-state-digest-bin-"));
  for (const [name, script] of Object.entries(stubs)) {
    const path = join(dir, name);
    writeFileSync(path, script);
    chmodSync(path, 0o755);
  }
  return dir;
}

test("parses a known fixture: milestone, gate tally, TODO, STATUS, KI titles", () => {
  const dir = makeFixture();
  const { status, stdout, stderr } = runDigest(["--no-gh", dir]);

  assert.equal(status, 0);
  assert.equal(stderr, "");

  // Every fact carries the file:line a session would open to see more. The
  // line numbers are the point — "read docs/STATUS.md" is what this replaces.
  assert.match(stdout, /CURRENT MILESTONE: M42 — The answer {2}\[docs\/milestones\/README\.md:7\]/);
  assert.match(
    stdout,
    /EXIT GATE: 1\/2 ticked, 1 descoped {2}\[docs\/milestones\/M42-the-answer\.md:7\]/,
  );

  // The marker gets its own line.
  assert.match(stdout, /ORDER \(TODO\.md rows, top down\): M42 → M43 {2}\[TODO\.md:4\]/);
  assert.match(stdout, /MARKED CURRENT: M42 {2}\[TODO\.md:4\]/);

  assert.match(stdout, /STATUS SAYS {2}\[docs\/STATUS\.md:5\]/);
  assert.match(stdout, /M42 is landing, 2026-09-02\. One PR is open and green\./);
  // The table is dropped — `gh pr list` answers that question live and better.
  assert.doesNotMatch(stdout, /\| #1 \| open \|/);
  // ...and so is a lead-in whose content the digest is not going to print.
  assert.doesNotMatch(stdout, /A fresh session must not miss:/);

  assert.match(stdout, /OPEN KIs: 2 —/);
  assert.match(stdout, /KI-7 A thing is broken in a way worth writing down/);
  assert.match(stdout, /KI-8 Another thing/);
  // Titles only, never bodies. This is the line between a digest and a second
  // copy of docs/known-issues/.
  assert.doesNotMatch(stdout, /xyzzy-body-marker/);
  // README.md is not a known issue.
  assert.doesNotMatch(stdout, /not a KI/);

  assert.match(stdout, /DRIFT: none detected/);
  // The one file this state implies: the gate box still open. Not the
  // struck-out one — descoped work is not outstanding work.
  assert.match(
    stdout,
    /NEXT READ: docs\/milestones\/M42-the-answer\.md:7 — 1 exit-gate box still open/,
  );
});

test("names each mechanical mismatch", () => {
  const dir = makeFixture({
    // The gate-close checklist's four flags, two of them left unflipped.
    "TODO.md": [
      "# TODO",
      "",
      "- [ ] **M43 Later** ← **current milestone**",
      "",
    ].join("\n"),
    "docs/STATUS.md": [
      "# STATUS",
      "",
      "## Where the work is right now",
      "",
      "Work continues on M99, which is not the current milestone.",
      "",
    ].join("\n"),
  });
  const { status, stdout } = runDigest(["--no-gh", dir]);

  assert.equal(status, 0);
  assert.match(stdout, /DRIFT: 3 — these are mismatches, not verdicts\. Fix the file that is wrong\./);
  assert.match(stdout, /marker says M43, milestones\/README\.md says M42/);
  assert.match(stdout, /first unchecked item is M43, not M42/);
  assert.match(stdout, /never mentions M42 — gate-close step 5/);
  assert.match(stdout, /NEXT READ: the DRIFT lines — 3 mechanical mismatch/);
});

test("stays inside its line and token budget on the real repo", () => {
  // Deliberately the real docs, not a fixture: the budget is a claim about
  // this repo's actual state files, and a fixture would never fail.
  const { status, stdout, stderr } = runDigest(["--no-gh"]);
  assert.equal(status, 0);
  assert.equal(stderr, "");

  const lines = stdout.trimEnd().split("\n").length;
  const tokens = Math.ceil(stdout.length / 4);
  assert.ok(
    lines <= MAX_LINES,
    `digest is ${lines} lines, budget is ${MAX_LINES}. Trim it or cap a list — see R1.`,
  );
  assert.ok(
    tokens <= MAX_TOKENS,
    `digest is ~${tokens} tokens, budget is ${MAX_TOKENS}. Trim it or cap a list — see R1.`,
  );
});

test("degrades with a stated line when gh and git are not on PATH at all", () => {
  const dir = makeFixture();
  const bin = makeBin({});
  const { status, stdout, stderr } = runDigest([dir], {
    env: { ...process.env, PATH: bin },
  });

  // Missing tooling costs the session a line of the digest, never the digest
  // and never the session.
  assert.equal(status, 0);
  assert.equal(stderr, "");
  assert.match(stdout, /OPEN PRS: \(gh unavailable\)/);
  assert.match(stdout, /WORKTREES: \(git unavailable\)/);
  assert.match(stdout, /ORIGIN\/MAIN: \(unavailable/);
  // The doc-derived half still works — that is the half that matters.
  assert.match(stdout, /CURRENT MILESTONE: M42 — The answer/);
});

test("degrades when gh is present but fails, e.g. unauthenticated", () => {
  const dir = makeFixture();
  const bin = makeBin({
    gh: '#!/bin/sh\necho "gh: To get started with GitHub CLI, please run: gh auth login" >&2\nexit 4\n',
  });
  const { status, stdout, stderr } = runDigest([dir], {
    env: { ...process.env, PATH: `${bin}:${process.env.PATH}` },
  });

  assert.equal(status, 0);
  assert.equal(stderr, "");
  assert.match(stdout, /OPEN PRS: \(gh unavailable\)/);
});

test("does not throw on a repo state with no open PRs", () => {
  const dir = makeFixture();
  const bin = makeBin({ gh: "#!/bin/sh\necho '[]'\n" });
  const { status, stdout, stderr } = runDigest([dir], {
    env: { ...process.env, PATH: `${bin}:${process.env.PATH}` },
  });

  assert.equal(status, 0);
  assert.equal(stderr, "");
  // "none" and "unavailable" are different answers and the digest must not
  // conflate them: an empty list is a fact about the repo, and gh not
  // answering is a fact about the machine.
  assert.match(stdout, /OPEN PRS: none/);
  assert.doesNotMatch(stdout, /OPEN PRS: \(/);
});

test("survives a repo with none of the four state sources", () => {
  const dir = mkdtempSync(join(tmpdir(), "wb-state-digest-empty-"));
  const { status, stdout, stderr } = runDigest(["--no-gh", dir]);

  assert.equal(status, 0);
  assert.equal(stderr, "");
  assert.match(stdout, /CURRENT MILESTONE: \(not found in docs\/milestones\/README\.md\)/);
  assert.match(stdout, /ORDER \(TODO\.md rows, top down\): none/);
  assert.match(stdout, /OPEN KIs: \(docs\/known-issues\/open not found\)/);
});

test("--json carries the facts and not the prose it read to find them", () => {
  const dir = makeFixture();
  const { status, stdout } = runDigest(["--no-gh", "--json", dir]);
  assert.equal(status, 0);

  const digest = JSON.parse(stdout);
  assert.equal(digest.milestone.id, "M42");
  assert.equal(digest.milestone.line, 7);
  assert.deepEqual(
    { ticked: digest.gate.ticked, open: digest.gate.open, descoped: digest.gate.descoped },
    { ticked: 1, open: 1, descoped: 1 },
  );
  assert.equal(digest.todo.first.id, "M42");
  assert.equal(digest.todo.marker.id, "M42");
  assert.deepEqual(digest.drift, []);
  assert.equal(digest.ki.items.length, 2);

  // The STATUS section is read whole so the drift check can look for the
  // milestone id in it. It must not be handed back out — in --json it would be
  // the largest field in the file, and re-emitting STATUS.md is the exact cost
  // this script exists to remove.
  assert.equal(digest.status.mentions, undefined);
  assert.ok(!stdout.includes("xyzzy-body-marker"));
});

test("MILESTONE PARTS gives one line per open part PR, with CI and review state", () => {
  const dir = makeFixture();
  // REST shapes (`gh api`), answered by path: the PR list, then per part PR
  // its head's check runs and its reviews.
  const prs = [
    { number: 401, title: "Part 2", head: { ref: "claude/m41-part2-drawer-is-cards", sha: "a401" }, created_at: "2026-10-10T00:00:00Z", draft: false },
    { number: 402, title: "Part 3", head: { ref: "claude/m41-part3-parked-origin", sha: "a402" }, created_at: "2026-10-10T00:00:00Z", draft: false },
    { number: 400, title: "Part 0", head: { ref: "claude/build-a-milestone-x", sha: "a400" }, created_at: "2026-10-09T00:00:00Z" },
  ];
  const checks401 = {
    check_runs: [
      { name: "unit", status: "completed", conclusion: "failure" },
      { name: "ci-ok", status: "completed", conclusion: "success" },
    ],
  };
  const checks402 = { check_runs: [{ name: "e2e", status: "in_progress", conclusion: null }] };
  const reviews401 = [
    { user: { login: "a" }, state: "CHANGES_REQUESTED" },
    { user: { login: "a" }, state: "APPROVED" },
    { user: { login: "b" }, state: "COMMENTED" },
  ];
  const bin = makeBin({
    gh: [
      "#!/bin/sh",
      'case "$2" in',
      `  *a401/check-runs*) echo '${JSON.stringify(checks401)}';;`,
      `  *a402/check-runs*) echo '${JSON.stringify(checks402)}';;`,
      `  *pulls/401/reviews*) echo '${JSON.stringify(reviews401)}';;`,
      "  *pulls/*/reviews*) echo '[]';;",
      `  *pulls\?state=open*) echo '${JSON.stringify(prs)}';;`,
      "  *) echo '[]';;",
      "esac",
      "",
    ].join("\n"),
  });
  const { status, stdout } = runDigest([dir], { env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } });

  assert.equal(status, 0);
  assert.match(stdout, /MILESTONE PARTS: 2 open, not merged/);
  assert.match(stdout, /  PR 401 \[claude\/m41-part2-drawer-is-cards\] ready, ci-ok green, approved/);
  assert.match(stdout, /  PR 402 \[claude\/m41-part3-parked-origin\] ready, CI pending, no review decision/);
  assert.doesNotMatch(stdout, /PR 400 \[/);
});

test("a draft's skipped ci-ok reads as not run, never as green", () => {
  const dir = makeFixture();
  const pr = { number: 403, title: "Part 4", draft: true, head: { ref: "claude/m41-part4-x", sha: "a403" } };
  const ready = { ...pr, number: 404, draft: false, head: { ref: "claude/m41-part5-y", sha: "a404" } };
  const run = (name, conclusion) => ({ name, status: conclusion ? "completed" : "in_progress", conclusion });
  const bin = makeBin({
    gh: [
      "#!/bin/sh",
      'case "$2" in',
      `  *a403/check-runs*) echo '${JSON.stringify({ check_runs: [run("sim", "skipped"), run("ci-ok", "skipped")] })}';;`,
      `  *a404/check-runs*) echo '${JSON.stringify({ check_runs: [run("sim", null), run("ci-ok", "skipped")] })}';;`,
      "  *reviews*) echo '[]';;",
      `  *) echo '${JSON.stringify([pr, ready])}';;`,
      "esac",
    ].join("\n"),
  });
  const { stdout } = runDigest([dir], { env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } });
  assert.match(stdout, /PR 403 \[claude\/m41-part4-x\] draft, ci-ok not run,/);
  // Marked ready on the same head: the draft's skipped run is still listed.
  assert.match(stdout, /PR 404 .* ready, CI pending,/);
});

test("MILESTONE PARTS prints nothing when gh fails, leaving that to OPEN PRS", () => {
  const dir = makeFixture();
  const bin = makeBin({ gh: "#!/bin/sh\necho 'HTTP 403' >&2\nexit 1\n" });
  const { status, stdout, stderr } = runDigest([dir], { env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } });
  assert.equal(status, 0);
  assert.equal(stderr, "");
  assert.match(stdout, /OPEN PRS: \(gh/);
  assert.doesNotMatch(stdout, /MILESTONE PARTS/);
});
