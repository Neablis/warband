import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { join } from "node:path";

// One line per time a guard denied a call or injected a note, so a milestone's
// retro can count what the guards did. The file sits in the git common dir, so
// every worktree and every subagent appends to the same log.
//
// session-metrics.mjs reads this shape; change both together:
//   {"t": "<ISO time>", "hook": "<hook name>", "decision": "deny" | "note"}

export const GUARD_LOG = "warband-guard-log.jsonl";

/** Appends one line for `hook`. Never throws: a log is worth less than the call it describes. */
export function recordGuard(cwd, hook, decision) {
  try {
    // No fallback to process.cwd(): a payload without a cwd must not write
    // into whichever repo the hook happened to be started from.
    if (typeof cwd !== "string" || !cwd) return;
    const common = execFileSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], {
      cwd,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      timeout: 3000,
    }).trim();
    if (!common) return;
    appendFileSync(
      join(common, GUARD_LOG),
      `${JSON.stringify({ t: new Date().toISOString(), hook, decision })}\n`,
    );
  } catch {
    // Not a repo, a read-only git dir, no git: the guard still did its job.
  }
}
