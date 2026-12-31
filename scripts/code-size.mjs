#!/usr/bin/env node
// `node scripts/code-size.mjs`: production lines per Rust file under crates/
// and apps/, against the cap in docs/plans/2026-12-30-architecture-grounding.md.
// Wired into scripts/lint.mjs, so it fails there too.
//
// Production lines are the lines before a file's first `#[cfg(test)]` module.
// Sibling `*_tests.rs` files are test-only and never count. 600 is the cap,
// 510 warns. Files already over the cap when the wall went up are
// grandfathered at their exact count: growing fails, and shrinking below the
// entry also fails until the entry is lowered or removed in the same change,
// so the list only ratchets down.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export const CAP = 600;
export const WARN_AT = 510;

// Exact production counts on main 2c66a75 (2026-12-30). Lower or delete an
// entry when its file shrinks; never raise one to get past a red check.
export const GRANDFATHERED = {
  "apps/batch/src/main.rs": 1131,
  "apps/sandbox/src/log.rs": 1109,
  "apps/sandbox/src/main.rs": 1392,
  "crates/sim/src/ai.rs": 1977,
  "crates/sim/src/arrows.rs": 612,
  "crates/sim/src/battle.rs": 1217,
  "crates/sim/src/combat.rs": 952,
  "crates/sim/src/fun.rs": 881,
  "crates/sim/src/scenario_file.rs": 634,
  "crates/sim/src/stats.rs": 898,
  "crates/view/src/draw.rs": 847,
  "crates/view/src/figure.rs": 635,
  "crates/view/src/input.rs": 740,
};

function rustFiles(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name);
    return e.isDirectory() ? rustFiles(path) : e.name.endsWith(".rs") ? [path] : [];
  });
}

/** Production lines in one file's text: everything before its test module. */
export function productionLines(text) {
  const lines = text.split("\n");
  // A trailing newline makes a final empty line that is not a line of code.
  if (lines.at(-1) === "") lines.pop();
  const testAt = lines.findIndex((line) => line.trim() === "#[cfg(test)]");
  return testAt === -1 ? lines.length : testAt;
}

/** Every measured file under `root`, as { rel, lines, grandfathered }. */
export function measure(root, grandfathered = GRANDFATHERED) {
  const files = ["crates", "apps"].flatMap((group) => {
    const base = join(root, group);
    if (!existsSync(base)) return [];
    return readdirSync(base).flatMap((pkg) => rustFiles(join(base, pkg, "src")));
  });
  return files
    .filter((path) => !path.endsWith("_tests.rs"))
    .map((path) => {
      const rel = path.slice(root.length + 1).split("\\").join("/");
      return { rel, lines: productionLines(readFileSync(path, "utf8")), grandfathered: grandfathered[rel] };
    })
    .sort((a, b) => b.lines - a.lines || a.rel.localeCompare(b.rel));
}

/** Grandfathered paths with no measured file: the entry outlived its file. */
export function staleGrandfathered(rows, grandfathered = GRANDFATHERED) {
  const seen = new Set(rows.map((r) => r.rel));
  return Object.keys(grandfathered).filter((rel) => !seen.has(rel));
}

/** The failures and warnings for measured rows. Warnings never fail. */
export function judge(rows) {
  const failures = [];
  const warnings = [];
  for (const { rel, lines, grandfathered } of rows) {
    if (grandfathered !== undefined) {
      if (lines > grandfathered)
        failures.push(`${rel}: ${lines} production lines, over its grandfathered ${grandfathered}; split it or shrink it, do not raise the entry`);
      else if (lines < grandfathered)
        failures.push(`${rel}: ${lines} production lines, under its grandfathered ${grandfathered}; lower or remove the entry in scripts/code-size.mjs so the ratchet holds`);
      else warnings.push(`${rel}: ${lines} production lines (grandfathered, cap ${CAP})`);
    } else if (lines > CAP) {
      failures.push(`${rel}: ${lines} production lines, over the ${CAP} cap; split it by responsibility`);
    } else if (lines >= WARN_AT) {
      warnings.push(`${rel}: ${lines} production lines, near the ${CAP} cap`);
    }
  }
  return { failures, warnings };
}

function main() {
  const rows = measure(process.cwd());
  const { failures, warnings } = judge(rows);
  for (const rel of staleGrandfathered(rows))
    failures.push(`${rel}: grandfathered in scripts/code-size.mjs but no such file; remove the entry`);
  for (const line of warnings) console.log(`  !! ${line}`);
  for (const line of failures) console.error(`code size: ${line}`);
  if (failures.length > 0) process.exit(1);
  console.log(`code size OK (${rows.length} files, cap ${CAP}, warn ${WARN_AT})`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
