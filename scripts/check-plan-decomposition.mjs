#!/usr/bin/env node
// A milestone plan must be deconstructable by subagents in parallel before
// any building starts: part 0 carries a subagent decomposition map, one row
// per part, in the shape docs/plans/README.md templates and
// docs/guidelines/building-a-milestone.md explains. This wall checks the
// shape a machine can judge: the map is there and first, every part has a
// row, file ownership does not overlap, dependencies form a DAG, no part is
// sized past one subagent's context, and the integration order is whole.
// Whether the split is *good* stays prose and review.
//
// Only milestone plans are walled: a file whose first heading is
// "# Plan: M<N>". Plans that predate the convention are grandfathered by
// name; delete an entry when its plan is deleted at milestone close.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export const COLUMNS = [
  "Part",
  "Owner",
  "Files owned",
  "Interface contracts",
  "Depends on",
  "Worktree / branch",
  "Acceptance",
  "Context",
];

// Plans on main when the wall went up (2026-12-30). A new milestone plan
// is never added here: it gets a map instead.
export const GRANDFATHERED = new Set([
  "2026-12-30-architecture-grounding.md",
  "2026-12-30-decisions-while-away.md",
  "2026-12-30-m4-the-first-troops.md",
]);

const REQUIRED_LINES = [
  "Interface-first",
  "Critical path",
  "Integration order",
  "Shared files (coordinator-sequenced)",
  "Coordinator",
  "Reviewer",
  "Measurement",
];

const cells = (line) =>
  line
    .trim()
    .replace(/^\||\|$/g, "")
    .split("|")
    .map((c) => c.trim());

const backticked = (text) => [...text.matchAll(/`([^`\n]+)`/g)].map((m) => m[1].trim());

/** True when two owned paths are the same file, or one is a folder holding the other. */
function overlaps(a, b) {
  const dir = (p) => (p.endsWith("/") ? p : `${p}/`);
  return a === b || b.startsWith(dir(a)) || a.startsWith(dir(b));
}

/** Every problem with one milestone plan's decomposition map, one line each. */
function planProblems(rel, milestone, text) {
  const found = [];
  const fail = (message) => found.push(`${rel}: ${message}`);
  const lines = text.split("\n");

  const mapAt = lines.findIndex((l) => l.trim() === "## Subagent decomposition map");
  if (mapAt === -1) {
    fail('no "## Subagent decomposition map" section; template in docs/plans/README.md');
    return found;
  }
  const firstPart = lines.findIndex((l) => /^### Part \d+:/.test(l));
  if (firstPart !== -1 && mapAt > firstPart)
    fail("the decomposition map must come before the first part section");

  // The map section runs to the next heading of its level or above.
  let mapEnd = mapAt + 1;
  while (mapEnd < lines.length && !/^#{1,2} /.test(lines[mapEnd])) mapEnd += 1;
  const section = lines.slice(mapAt + 1, mapEnd);

  const table = section.filter((l) => l.trim().startsWith("|"));
  if (table.length < 3) {
    fail("the decomposition map needs a table with one row per part");
    return found;
  }
  const header = cells(table[0]);
  if (header.join(" | ") !== COLUMNS.join(" | "))
    fail(`map columns must be exactly: ${COLUMNS.join(" | ")}`);

  const rows = new Map();
  for (const line of table.slice(1)) {
    const row = cells(line);
    if (row.every((c) => /^:?-{3,}:?$/.test(c))) continue; // the separator
    if (row.length !== COLUMNS.length) {
      fail(`map row "${row[0] ?? line.trim()}" has ${row.length} cells, not ${COLUMNS.length}`);
      continue;
    }
    const part = Number(/^(\d+)\b/.exec(row[0])?.[1]);
    if (!part) {
      fail(`map row "${row[0]}" does not start with a part number`);
      continue;
    }
    if (rows.has(part)) fail(`part ${part} has two rows; one part, one owner`);
    rows.set(part, row);
    row.forEach((cell, i) => {
      if (!cell || cell === "—" || cell === "-" || /\b(TBD|TODO)\b/i.test(cell))
        fail(`part ${part}: ${COLUMNS[i]} is empty or a placeholder`);
    });
  }

  const partSections = lines
    .map((l) => /^### Part (\d+):/.exec(l)?.[1])
    .filter(Boolean)
    .map(Number);
  for (const part of partSections)
    if (!rows.has(part)) fail(`part ${part} has no row in the decomposition map`);
  for (const part of rows.keys())
    if (!partSections.includes(part)) fail(`map row for part ${part} has no "### Part ${part}:" section`);

  // File ownership is exclusive across parallel parts, and shared files
  // belong to no row: they are coordinator-sequenced, edited by one owner
  // at integration time, never by two builders at once.
  const sharedLine = section.find((l) => l.includes("**Shared files (coordinator-sequenced):**")) ?? "";
  const shared = backticked(sharedLine).filter((p) => p.includes("/") || p.endsWith(".md"));
  const owned = [];
  for (const [part, row] of rows) {
    const files = backticked(row[2]);
    if (files.length === 0) fail(`part ${part}: Files owned names no backticked path`);
    for (const file of files) {
      const other = owned.find((o) => overlaps(o.file, file));
      if (other) fail(`\`${file}\` is owned by both part ${other.part} and part ${part}`);
      if (shared.some((s) => overlaps(s, file)))
        fail(`shared file \`${file}\` is in part ${part}'s row; shared files are coordinator-sequenced`);
      owned.push({ part, file });
    }
  }

  // Dependencies: "none", or part numbers before the first ";", with what
  // may run in parallel after it. They must name real parts and form a DAG.
  const deps = new Map();
  for (const [part, row] of rows) {
    const head = row[4].split(";")[0].trim();
    const list = /^none\b/i.test(head) ? [] : [...head.matchAll(/\d+/g)].map((m) => Number(m[0]));
    deps.set(part, list);
    for (const dep of list)
      if (!rows.has(dep)) fail(`part ${part} depends on part ${dep}, which has no row`);
  }
  const visiting = new Set();
  const done = new Set();
  const walk = (part) => {
    if (done.has(part)) return false;
    if (visiting.has(part)) return true;
    visiting.add(part);
    const cyclic = (deps.get(part) ?? []).some((dep) => rows.has(dep) && walk(dep));
    visiting.delete(part);
    done.add(part);
    return cyclic;
  };
  if ([...rows.keys()].some(walk)) fail("the dependencies form a cycle; they must be a DAG");

  for (const [part, row] of rows) {
    const branch = new RegExp(`(?:claude|sunny)/m${milestone}-part${part}-[a-z0-9-]+`).test(row[5]);
    if (!branch)
      fail(`part ${part}: Worktree / branch must name its slot and \`claude/m${milestone}-part${part}-<slug>\` or \`sunny/m${milestone}-part${part}-<slug>\``);
    if (!/red/i.test(row[6]) || !/(hash|matrix|scoped|test|picture|perf|fun)/i.test(row[6]))
      fail(`part ${part}: acceptance must name its red-first test and its scoped, hash or matrix evidence`);
    const context = Number(/(\d+)\s*files?\b/.exec(row[7])?.[1]);
    if (!context) fail(`part ${part}: Context must estimate files, like "~10 files"`);
    else if (context > 15) fail(`part ${part}: ~${context} files is over the ~15-file one-subagent context; split it`);
  }

  for (const label of REQUIRED_LINES) {
    const line = section.find((l) => l.includes(`**${label}:**`));
    const value = line?.split(`**${label}:**`)[1]?.trim();
    if (!value || /\b(TBD|TODO)\b/i.test(value)) fail(`the map needs a "**${label}:**" line with a real value`);
  }
  const orderLine = section.find((l) => l.includes("**Integration order:**")) ?? "";
  const order = [...orderLine.split("**Integration order:**")[1]?.matchAll(/\d+/g) ?? []].map((m) =>
    Number(m[0]),
  );
  if (order.length !== rows.size || ![...rows.keys()].every((part) => order.includes(part)))
    fail("the integration order must name every part exactly once, in stack order");

  return found;
}

/** Every problem with the milestone plans under `root`, one line each. */
export function problems(root) {
  const dir = join(root, "docs/plans");
  if (!existsSync(dir)) return [];
  const found = [];
  for (const file of readdirSync(dir).filter((f) => f.endsWith(".md") && f !== "README.md").sort()) {
    if (GRANDFATHERED.has(file)) continue;
    const text = readFileSync(join(dir, file), "utf8");
    const milestone = /^# Plan: M(\d+)\b/m.exec(text)?.[1];
    if (!milestone) continue; // not a milestone plan
    found.push(...planProblems(`docs/plans/${file}`, milestone, text));
  }
  return found;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = problems(process.cwd());
  for (const line of found) console.error(line);
  if (found.length > 0) {
    console.error(
      "\nA plan that cannot be handed to subagents in parallel is not a plan yet: " +
        "docs/guidelines/building-a-milestone.md, template in docs/plans/README.md.",
    );
    process.exit(1);
  }
  console.log("plan decomposition OK");
}
