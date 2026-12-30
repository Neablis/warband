import { existsSync, readFileSync, readdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { PART_BRANCH } from "./hooks/lib/part-branch.mjs";

// The state digest: "where are we", printed at every session start by
// .claude/hooks/session-start.sh so nobody has to read four files to find out.
//
// Rules:
//   1. Facts only, each with a file:line citation. No judgement: when two files
//      disagree it says so under DRIFT and leaves the verdict to a person.
//   2. A fixed budget. Every list is capped, and a test fails if it outgrows it.
//   3. It never fails. Every section is guarded and it always exits 0, because a
//      digest is worth less than a session.
import {
  plain,
  truncate,
  milestoneId,
  readCurrentMilestone,
  readMilestoneGate,
  readTodo,
  readStatus,
  findDrift,
  inFlightMilestones,
  readMilestoneIndex,
} from "./lib/roadmap-read.mjs";

// The state digest: "where are we", printed at every session start by
// .claude/hooks/session-start.sh so nobody has to read four files to find out.
//
// Rules:
//   1. Facts only, each with a file:line citation. No judgement: when two files
//      disagree it says so under DRIFT and leaves the verdict to a person.
//   2. A fixed budget. Every list is capped, and a test fails if it outgrows it.
//   3. It never fails. Every section is guarded and it always exits 0, because a
//      digest is worth less than a session.

const DEFAULT_ROOT = fileURLToPath(new URL("..", import.meta.url));

const KI_TITLE_MAX = 54;
const STATUS_LINE_MAX = 96;
const STATUS_LINES = 3;
const WRAP_COLS = 98;
// Every list here is capped, so the output length is bounded no matter how the
// repo grows. That is the difference between a digest and a second STATUS.md:
const KI_NEWEST = 5;
const PR_MAX_LINES = 8;
// `gh` may be absent, logged out, or talking to a slow network. None of those
// may hold up a session start, so the call is capped and its failure is a
// printed line rather than an exception.
const GH_TIMEOUT_MS = 5000;
const GIT_TIMEOUT_MS = 5000;

/** Runs a command, returning null on any failure at all (missing, timeout, non-zero). */
function run(cmd, args, { cwd, timeout }) {
  try {
    const result = spawnSync(cmd, args, { cwd, timeout, encoding: "utf8" });
    if (result.error || result.status !== 0) return null;
    return (result.stdout ?? "").trim();
  } catch {
    return null;
  }
}

function readLines(path) {
  if (!existsSync(path)) return null;
  try {
    return readFileSync(path, "utf8").split("\n");
  } catch {
    return null;
  }
}

// --- extraction -------------------------------------------------------------

/** KI titles, never KI bodies. The list is the index; the files are the detail. */
function readKnownIssues(root) {
  const rel = "docs/known-issues/open";
  let names;
  try {
    names = readdirSync(join(root, rel))
      .filter((f) => f.endsWith(".md") && f !== "README.md")
      .sort();
  } catch {
    return { rel, missing: true, items: [] };
  }
  const items = [];
  for (const name of names) {
    const lines = readLines(join(root, rel, name)) ?? [];
    const heading = lines.find((l) => /^#{1,6}\s+\S/.test(l));
    const text = plain((heading ?? name.replace(/\.md$/, "")).replace(/^#{1,6}\s+/, ""));
    const split = /^(KI-[\w-]+)\s*[—:-]\s*(.*)$/.exec(text);
    items.push(
      split ? `${split[1]} ${truncate(split[2], KI_TITLE_MAX)}` : truncate(text, KI_TITLE_MAX + 10),
    );
  }
  return { rel, items };
}

function readGit(root) {
  const branch = run("git", ["rev-parse", "--abbrev-ref", "HEAD"], {
    cwd: root,
    timeout: GIT_TIMEOUT_MS,
  });
  const log = run("git", ["log", "--oneline", "-5", "origin/main"], {
    cwd: root,
    timeout: GIT_TIMEOUT_MS,
  });
  const worktrees = run("git", ["worktree", "list"], { cwd: root, timeout: GIT_TIMEOUT_MS });
  const ahead = run("git", ["rev-list", "--count", "origin/main..HEAD"], {
    cwd: root,
    timeout: GIT_TIMEOUT_MS,
  });
  return {
    branch,
    ahead: ahead === null ? null : Number(ahead),
    mainLog: log === null ? null : log.split("\n").filter(Boolean),
    worktrees: worktrees === null ? null : worktrees.split("\n").filter(Boolean).length,
  };
}

/**
 * One word for a PR's checks. `ci-ok` is the one required check (CLAUDE.md
 * rule 4), so when it has reported it is the answer; otherwise the worst of
 * the rest. Check runs carry status/conclusion, commit statuses carry state.
 * A draft's run skips every job, `ci-ok` too: that is "not run", not green.
 */
function summarizeChecks(rollup) {
  if (!Array.isArray(rollup) || rollup.length === 0) return "no checks";
  const verdict = (c) => {
    const v = String(c?.conclusion || c?.state || "").toUpperCase();
    if (c?.status && String(c.status).toUpperCase() !== "COMPLETED") return "pending";
    if (["SUCCESS", "NEUTRAL", "SKIPPED"].includes(v)) return "green";
    if (["PENDING", "EXPECTED", "QUEUED", ""].includes(v)) return "pending";
    return "red";
  };
  const required = rollup.find((c) => (c?.name ?? c?.context) === "ci-ok");
  const all = rollup.map(verdict);
  if (String(required?.conclusion ?? "").toUpperCase() === "SKIPPED") {
    // Marked ready since: the new run has no `ci-ok` until its jobs finish.
    return all.includes("pending") ? "CI pending" : "ci-ok not run";
  }
  if (required) return `ci-ok ${verdict(required)}`;
  return `CI ${all.includes("red") ? "red" : all.includes("pending") ? "pending" : "green"}`;
}

/**
 * What GraphQL's `reviewDecision` would say, from REST reviews: each
 * reviewer's latest approving or blocking review counts; comments do not.
 */
function reviewDecision(reviews) {
  const latest = new Map();
  for (const r of reviews) {
    if (r?.state === "APPROVED" || r?.state === "CHANGES_REQUESTED" || r?.state === "DISMISSED") {
      latest.set(r.user?.login ?? "", r.state);
    }
  }
  const states = [...latest.values()];
  if (states.includes("CHANGES_REQUESTED")) return "changes requested";
  if (states.includes("APPROVED")) return "approved";
  return "no review decision";
}

/**
 * Open PRs. `gh` is optional infrastructure: it may not be installed, may not
 * be authenticated, and may be slow. Every one of those prints "(gh
 * unavailable)" and costs the session nothing.
 *
 * REST only (`gh api`), as in pr-digest.mjs. REST has no review decision field,
 * so it is derived from each reviewer's latest review. Checks and reviews
 * are fetched for milestone parts alone, since those are the only lines that
 * print them.
 */
function readPullRequests(root, { skip }) {
  if (skip) return { unavailable: "--no-gh" };
  const api = (path) => {
    const out = run("gh", ["api", path], { cwd: root, timeout: GH_TIMEOUT_MS });
    if (out === null) return null;
    try {
      return JSON.parse(out);
    } catch {
      return undefined;
    }
  };
  const parsed = api("repos/{owner}/{repo}/pulls?state=open&per_page=20");
  if (parsed === null) return { unavailable: "gh unavailable" };
  if (parsed === undefined) return { unavailable: "gh returned unparseable JSON" };
  if (!Array.isArray(parsed)) return { unavailable: "gh returned an unexpected shape" };
  const prs = parsed.map((pr) => ({
    number: pr.number,
    title: String(pr.title ?? ""),
    branch: String(pr.head?.ref ?? ""),
    sha: String(pr.head?.sha ?? ""),
    created: String(pr.created_at ?? "").slice(0, 10),
    draft: pr.draft === true,
  }));
  for (const pr of prs.filter((p) => PART_BRANCH.test(p.branch)).slice(0, PR_MAX_LINES)) {
    const checks = pr.sha ? api(`repos/{owner}/{repo}/commits/${pr.sha}/check-runs?per_page=100`) : null;
    pr.ci = Array.isArray(checks?.check_runs) ? summarizeChecks(checks.check_runs) : "checks unread";
    const reviews = api(`repos/{owner}/{repo}/pulls/${pr.number}/reviews?per_page=100`);
    pr.review = Array.isArray(reviews) ? reviewDecision(reviews) : "reviews unread";
  }
  return { prs };
}

// --- drift ------------------------------------------------------------------

// --- rendering --------------------------------------------------------------

function wrap(items, separator, indent, cols) {
  const out = [];
  let line = "";
  for (const item of items) {
    const candidate = line ? `${line}${separator}${item}` : item;
    if (candidate.length + indent.length > cols && line) {
      out.push(indent + line);
      line = item;
    } else {
      line = candidate;
    }
  }
  if (line) out.push(indent + line);
  return out;
}

function render(d) {
  const out = [];
  const cite = (rel, line) => (line ? `  [${rel}:${line}]` : `  [${rel}]`);

  out.push(`STATE DIGEST — ${d.branch ?? "unknown branch"} — facts only, cited; \`node scripts/state-digest.mjs\``);
  out.push("");

  out.push(
    d.milestone.label
      ? `CURRENT MILESTONE: ${d.milestone.label}${cite(d.milestone.rel, d.milestone.line)}`
      : `CURRENT MILESTONE: (not found in ${d.milestone.rel})`,
  );
  if (d.gate?.line !== undefined) {
    const descoped = d.gate.descoped ? `, ${d.gate.descoped} descoped` : "";
    out.push(
      `  EXIT GATE: ${d.gate.ticked}/${d.gate.ticked + d.gate.open} ticked${descoped}` +
        cite(d.gate.rel, d.gate.line),
    );
  }
  out.push(
    d.todo.first
      ? `ORDER (TODO.md rows, top down): ${d.todo.order.map((r) => r.id).join(" → ")}` +
          (d.todo.paused?.length ? `  (paused: ${d.todo.paused.map((r) => r.id).join(", ")})` : "") +
          cite(d.todo.rel, d.todo.first.line)
      : `ORDER (TODO.md rows, top down): none${cite(d.todo.rel)}`,
  );
  if (d.todo.marker) {
    out.push(
      `  MARKED CURRENT: ${d.todo.marker.id ?? "?"}${cite(d.todo.rel, d.todo.marker.line)}`,
    );
  }
  out.push("");

  out.push(`STATUS SAYS${cite(d.status.rel, d.status.line)}`);
  for (const line of d.status.said ?? []) out.push(`  ${line}`);
  if (!d.status.said?.length) out.push("  (no leading block found)");
  out.push("");

  if (d.drift.length === 0) {
    out.push("DRIFT: none detected by the mechanical checks.");
  } else {
    out.push(`DRIFT: ${d.drift.length} — these are mismatches, not verdicts. Fix the file that is wrong.`);
    for (const line of d.drift) out.push(`  - ${line}`);
  }
  out.push("");

  if (d.prs.unavailable) {
    out.push(`OPEN PRS: (${d.prs.unavailable})`);
  } else if (d.prs.prs.length === 0) {
    out.push("OPEN PRS: none");
  } else {
    out.push(`OPEN PRS: ${d.prs.prs.length}`);
    for (const pr of d.prs.prs.slice(0, PR_MAX_LINES)) {
      out.push(`  #${pr.number} ${truncate(pr.title, 62)} [${pr.branch}] ${pr.created}`);
    }
    if (d.prs.prs.length > PR_MAX_LINES) {
      out.push(`  …and ${d.prs.prs.length - PR_MAX_LINES} more (node scripts/pr-digest.mjs)`);
    }
  }

  // One line per open milestone part, so the orchestrator sees where each
  // part's PR stands without a gh call per PR. Merged parts have left this list.
  // Without gh it prints nothing: OPEN PRS already says gh is unavailable.
  if (!d.prs.unavailable) {
    const parts = d.prs.prs.filter((pr) => PART_BRANCH.test(pr.branch));
    if (parts.length > 0) {
      out.push(`MILESTONE PARTS: ${parts.length} open, not merged`);
      for (const pr of parts.slice(0, PR_MAX_LINES)) {
        out.push(`  PR ${pr.number} [${pr.branch}] ${pr.draft ? "draft" : "ready"}, ${pr.ci ?? "checks unread"}, ${pr.review ?? "reviews unread"}`);
      }
    }
  }

  out.push(
    d.git.worktrees === null
      ? "WORKTREES: (git unavailable)"
      : `WORKTREES: ${d.git.worktrees}`,
  );

  if (d.git.mainLog) {
    out.push("ORIGIN/MAIN:");
    for (const line of d.git.mainLog) out.push(`  ${truncate(line, 92)}`);
  } else {
    out.push("ORIGIN/MAIN: (unavailable — no origin/main, or git is not on PATH)");
  }
  if (typeof d.git.ahead === "number" && d.git.ahead > 0) {
    out.push(`  this branch is ${d.git.ahead} commit(s) ahead of origin/main`);
  }
  out.push("");

  if (d.ki.missing) {
    out.push(`OPEN KIs: (${d.ki.rel} not found)`);
  } else {
    // A count and a grep, not a list: "has somebody filed my symptom?" is
    // answered by the grep, and a list of titles is most of the budget.
    out.push(`OPEN KIs: ${d.ki.items.length} — before calling anything flaky, grep ${d.ki.rel}/ for the symptom (CLAUDE.md rule 2).`);
    const newest = d.ki.items.slice(-KI_NEWEST);
    if (newest.length) {
      out.push(`  newest ${newest.length}:`);
      out.push(...wrap(newest, " / ", "    ", WRAP_COLS));
    }
  }
  out.push("");

  out.push(`NEXT READ: ${d.nextRead}`);
  out.push(
    "INSTEAD OF READING: `node scripts/milestones.mjs` (the table + disagreements) · " +
      "`node scripts/candidates.mjs` (unscheduled ideas)",
  );
  return out.join("\n");
}

/** The one file this state implies. Deterministic, not a recommendation engine. */
function nextRead({ drift, gate, milestone, status }) {
  const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;
  if (drift.length > 0) {
    return `the DRIFT lines — ${plural(drift.length, "mechanical mismatch", "mechanical mismatches")} above need the judgement a script cannot make.`;
  }
  if (gate?.line !== undefined && gate.open > 0) {
    return `${gate.rel}:${gate.line} — ${plural(gate.open, "exit-gate box", "exit-gate boxes")} still open. That is what is left of ${milestone.id ?? "the milestone"}.`;
  }
  if (status.line) return `${status.rel}:${status.line} — the in-flight block, in full.`;
  return `${milestone.rel} — nothing else is out of place.`;
}

// --- entry point ------------------------------------------------------------

function collect(root, options) {
  const milestone = readCurrentMilestone(root);
  const gate = readMilestoneGate(root, milestone.id);
  const todo = readTodo(root);
  const status = readStatus(root);
  const ki = readKnownIssues(root);
  const git = readGit(root);
  const prs = readPullRequests(root, options);
  let inFlight = [];
  try {
    inFlight = inFlightMilestones(readMilestoneIndex(root));
  } catch {
    // Advisory: a milestone file the index cannot read must not cost the session.
  }
  const drift = findDrift({ milestone, todo, gate, status, inFlight });
  // `mentions` is the whole section, read only so the drift check can ask
  // whether the milestone id appears in it. It must not reach the output — in
  // --json it would be the single largest field, and printing STATUS.md back
  // is the exact thing this script exists to stop.
  delete status.mentions;
  const digest = {
    branch: git.branch,
    milestone,
    gate,
    todo,
    status,
    ki,
    git,
    prs,
    drift,
  };
  digest.nextRead = nextRead({ drift, gate, milestone, status });
  return digest;
}

function main(argv) {
  const args = argv.slice(2);
  const options = { skip: args.includes("--no-gh") };
  const asJson = args.includes("--json");
  const root = args.find((a) => !a.startsWith("--")) ?? DEFAULT_ROOT;

  const digest = collect(root, options);
  if (asJson) {
    // The machine shape carries everything, including the KI titles and the
    // status lines the human view truncates.
    process.stdout.write(`${JSON.stringify(digest, null, 2)}\n`);
  } else {
    process.stdout.write(`${render(digest)}\n`);
  }
}

try {
  main(process.argv);
} catch (error) {
  // Advisory to the end: this is wired into SessionStart, and no failure here
  // is worth a failed session. Say what broke and get out of the way.
  process.stderr.write(`state-digest: could not build the digest (${error?.message ?? error})\n`);
}
process.exitCode = 0;
