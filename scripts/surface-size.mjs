#!/usr/bin/env node
// `node scripts/surface-size.mjs`: how big are the files every session reads first?
// `node scripts/surface-size.mjs --check`: fail when one is over its budget.
//
// Whatever sits at the top of a session's context is read again on every later
// call, so growth here is paid many times over. Budgets catch it early. They are
// data in this file, next to the report that motivates them.

import { statSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";

// path -> byte budget. `null` is reported but not walled: a backlog's size is
// not a prose problem, and a wall there would only make entries vaguer.
// Raising a budget is a decision to record in the commit that raises it, not a
// reflex when the check goes red.
const BUDGETS = {
  "TODO.md": 12_000,
  "docs/milestones/README.md": 20_000,
  "docs/STATUS.md": 12_000,
  "AGENTS.md": 20_000,
  "CLAUDE.md": 10_000,
  "docs/known-issues/open/": null,
};

// The retirement line. A wall that only fires OVER budget has one remedy left
// by the time it fires — a crisis trim against a red build, or a raised
// budget. Past this fraction a file is `near`: nothing fails, the report says
// so, and `node scripts/milestone.mjs close` lists a retirement pass for it, so the trim
// happens on a calm cadence rather than under pressure. The procedure is
// docs/guidelines/retiring-a-rule.md. 0.85 sits below the 0.9 the headroom
// test in __tests__/surface-size.test.mjs fails at, so the warning always
// arrives before the red.
export const NEAR_AT = 0.85;

function sizeOf(root, rel) {
  const full = join(root, rel);
  if (rel.endsWith("/")) {
    try {
      return readdirSync(full)
        .filter((f) => f.endsWith(".md"))
        .reduce((n, f) => n + statSync(join(full, f)).size, 0);
    } catch {
      return null;
    }
  }
  try {
    return statSync(full).size;
  } catch {
    return null;
  }
}

/** The same paths at a git ref, for a before/after that needs no bookkeeping. */
function sizeAtRef(root, rel, ref) {
  try {
    if (rel.endsWith("/")) {
      const names = execFileSync("git", ["ls-tree", "--name-only", `${ref}:${rel.replace(/\/$/, "")}`], {
        cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
      }).trim().split("\n").filter((n) => n.endsWith(".md"));
      let total = 0;
      for (const n of names) {
        total += Number(
          execFileSync("git", ["cat-file", "-s", `${ref}:${rel}${n}`], {
            cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
          }).trim(),
        );
      }
      return total;
    }
    return Number(
      execFileSync("git", ["cat-file", "-s", `${ref}:${rel}`], {
        cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
      }).trim(),
    );
  } catch {
    return null; // the path did not exist at that ref
  }
}

export function collect(root, { since } = {}) {
  return Object.entries(BUDGETS).map(([rel, budget]) => {
    const bytes = sizeOf(root, rel);
    const was = since ? sizeAtRef(root, rel, since) : null;
    return {
      rel,
      bytes,
      budget,
      was,
      over: budget !== null && bytes !== null && bytes > budget,
      near: budget !== null && bytes !== null && bytes <= budget && bytes > budget * NEAR_AT,
    };
  });
}

function fmt(n) {
  return n === null ? "—" : n.toLocaleString();
}

function main() {
  const root = process.env.CLAUDE_PROJECT_DIR ?? process.cwd();
  const argv = process.argv.slice(2);
  const check = argv.includes("--check");
  const i = argv.indexOf("--since");
  const since = i >= 0 ? argv[i + 1] : undefined;

  const rows = collect(root, { since });
  const total = rows.reduce((n, r) => n + (r.bytes ?? 0), 0);
  const totalWas = since ? rows.reduce((n, r) => n + (r.was ?? 0), 0) : null;

  if (argv.includes("--json")) {
    console.log(JSON.stringify({ rows, total, totalWas }, null, 2));
  } else {
    const w = Math.max(...rows.map((r) => r.rel.length));
    console.log(`FIRST-READ SURFACE${since ? `  (vs ${since})` : ""}`);
    console.log("");
    for (const r of rows) {
      // An unchanged file prints nothing rather than "+0 (0%)": a column of
      // zeroes is noise that hides the rows that did move.
      const delta =
        r.was === null || r.was === undefined || r.was === r.bytes
          ? ""
          : `  ${r.was > r.bytes ? "-" : "+"}${fmt(Math.abs(r.was - r.bytes))}` +
            (r.was ? ` (${(((r.bytes - r.was) / r.was) * 100).toFixed(0)}%)` : "");
      const budget = r.budget === null ? "not walled" : `budget ${fmt(r.budget)}`;
      console.log(
        `  ${r.over ? "XX" : r.near ? "!!" : "OK"}  ${r.rel.padEnd(w)}  ${fmt(r.bytes).padStart(9)} B` +
          `  ~${fmt(Math.round((r.bytes ?? 0) / 4)).padStart(7)} tok  ${budget}${delta}`,
      );
    }
    console.log("");
    console.log(
      `  TOTAL ${fmt(total)} B  ~${fmt(Math.round(total / 4))} tok` +
        (totalWas ? `   was ${fmt(totalWas)} B  (${(((total - totalWas) / totalWas) * 100).toFixed(0)}%)` : ""),
    );
    console.log("");
    console.log("  Byte counts prove the SURFACE shrank, not that sessions got cheaper.");
      const near = rows.filter((r) => r.near);
    if (near.length) {
      console.log("");
      for (const r of near) {
        console.log(
          `  !! ${r.rel} is at ${Math.round((r.bytes / r.budget) * 100)}% of its budget — ` +
            "due a retirement pass, not a raise: docs/guidelines/retiring-a-rule.md",
        );
      }
    }
  }

  if (!check) return;
  const over = rows.filter((r) => r.over);
  if (over.length === 0) {
    console.log("");
    console.log(`surface wall OK (${rows.filter((r) => r.budget !== null).length} files within budget)`);
    return;
  }
  console.error("");
  for (const r of over) {
    console.error(
      `surface wall: ${r.rel} is ${fmt(r.bytes)} B, over its ${fmt(r.budget)} B budget by ${fmt(r.bytes - r.budget)}.`,
    );
  }
  console.error(
    `\nThis is a first-read file — every session pays it, and the 2026-09-02 review\n` +
      `measured a 51.3x re-read multiplier on what sits at the top of a context.\n` +
      `Move the narrative to where it belongs (a milestone file, a retro, an archive)\n` +
      `and leave a pointer, per docs/milestones/README.md's gate-close checklist.\n` +
      `Raising the budget is a decision to record, not a way past this.`,
  );
  process.exit(1);
}

// pathToFileURL, not string interpolation: on Windows, or when the path holds a space or a
// URL-reserved character, `file://${argv[1]}` never equals import.meta.url, main() is skipped and
// the script exits 0 having done NOTHING. For surface-size that means `node scripts/surface-size.mjs --check` — a
// lint wall — passing silently, which is the exact silent-success class this branch spent its time
// hunting. The argv[1] guard is not decoration: pathToFileURL(undefined) THROWS, so without it
// merely IMPORTING this module (as the tests do, and as `node -e "import(...)"` does) crashes
// before any export is reachable. Found by running it immediately after applying the fix above.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
