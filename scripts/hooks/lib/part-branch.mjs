import { execFileSync } from "node:child_process";

// A milestone part's branch: `claude/m<N>-part<K>-<slug>` or
// `sunny/m<N>-part<K>-<slug>` (M6 onward, matching part 0), with K >= 1 and N a
// milestone number with an optional letter. Part 0 is prose only and lives on the
// session's own branch, which never matches. The part-only rules (opens as a
// draft, the review nudge after a push) apply on these branches and nowhere else.
export const PART_BRANCH = /^(?:claude|sunny)\/m\d+[a-z]?-part[1-9]\d*/;

/** True when `branch` (optionally `owner:branch` or `refs/heads/...`) is a part's. */
export function isPartBranch(branch) {
  if (typeof branch !== "string") return false;
  return PART_BRANCH.test(branch.replace(/^[^:/]+:/, "").replace(/^refs\/heads\//, ""));
}

/**
 * The branch checked out at `cwd`, or null (detached, not a repo, no git).
 * `symbolic-ref` rather than `rev-parse --abbrev-ref` so an unborn branch
 * still answers.
 */
export function currentBranch(cwd) {
  try {
    return (
      execFileSync("git", ["symbolic-ref", "--short", "-q", "HEAD"], {
        cwd: typeof cwd === "string" && cwd ? cwd : process.cwd(),
        encoding: "utf8",
        stdio: ["ignore", "pipe", "ignore"],
        timeout: 3000,
      }).trim() || null
    );
  } catch {
    return null;
  }
}
