#!/usr/bin/env node
// The brief for one milestone part, from its plan and git.
//
//   node scripts/brief.mjs <M> <part> [--plan <path>|<ref>:<path>] [--base <branch>] [--fix <findings file>]
//
// It reads the plan's "### Part <K>:" section and prints every field
// implementer-brief-check asks for; the hook stays the check. When the plan
// carries a subagent decomposition map, the part's row sets its branch, its
// owned files and its base: the last dependency in integration order, so a
// part parallel with the one below it branches from what it depends on, not
// from its neighbour. Without a map (grandfathered plans) the base is the
// part below. Without --plan it takes the plan for M<N> from docs/plans/ in
// the working tree. --fix briefs a follow-up on the part's existing branch.
// --base overrides the branch a part sits on, for part 1 of a milestone
// stacked on one that is not merged.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

function fail(message) {
  console.error(`brief: ${message}`);
  process.exit(1);
}

const USAGE = "usage: brief.mjs <M> <part> [--plan <path>|<ref>:<path>] [--base <branch>] [--fix <findings file>]";

const argv = process.argv.slice(2);
const flags = {};
const rest = [];
for (let i = 0; i < argv.length; i += 1) {
  if (["--plan", "--base", "--fix"].includes(argv[i])) {
    if (!argv[i + 1]) fail(USAGE);
    flags[argv[i].slice(2)] = argv[(i += 1)];
  } else rest.push(argv[i]);
}
const milestone = /^M?(\d+)$/i.exec(rest[0] ?? "")?.[1];
const part = /^\d+$/.test(rest[1] ?? "") ? Number(rest[1]) : null;
if (!milestone || part === null || rest.length !== 2) fail(USAGE);

const git = (args) => execFileSync("git", args, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
let root;
try {
  root = git(["rev-parse", "--show-toplevel"]);
} catch {
  fail("not a git checkout");
}

function readPlan() {
  const spec = flags.plan;
  if (spec) {
    const colon = spec.indexOf(":");
    try {
      if (colon > 0) return { text: git(["show", spec]), where: `\`git show ${spec}\`` };
      return { text: readFileSync(spec, "utf8"), where: spec };
    } catch {
      fail(`cannot read the plan at ${spec}`);
    }
  }
  const dir = join(root, "docs/plans");
  const names = existsSync(dir) ? readdirSync(dir).filter((n) => n.endsWith(".md")).sort() : [];
  const title = new RegExp(`^# Plan: M${milestone}\\b`, "m");
  const found = names.filter((n) => title.test(readFileSync(join(dir, n), "utf8")));
  if (found.length !== 1) {
    fail(
      `${found.length === 0 ? "no plan" : "more than one plan"} for M${milestone} in docs/plans/; ` +
        "name it with --plan <path> or --plan <ref>:<path>",
    );
  }
  return { text: readFileSync(join(dir, found[0]), "utf8"), where: `docs/plans/${found[0]}` };
}

const plan = readPlan();
if (!new RegExp(`^# Plan: M${milestone}\\b`, "m").test(plan.text)) fail(`${plan.where} is not a plan for M${milestone}`);
const lines = plan.text.split("\n");
const start = lines.findIndex((l) => new RegExp(`^### Part ${part}:`).test(l));
if (start === -1) fail(`${plan.where} has no "### Part ${part}:" section`);
let end = start + 1;
while (end < lines.length && !/^#{1,3} /.test(lines[end])) end += 1;
const heading = lines[start].replace(/^### /, "");
const body = lines.slice(start + 1, end);

// "Part 1: process tools (`scripts/`, docs)" -> "process-tools".
const slug = (title) =>
  title
    .replace(/^(?:### )?Part \d+:\s*/, "")
    .split("(")[0]
    .toLowerCase()
    .replace(/^the /, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

/** The branch part `k` has, locally or on origin, else null. */
function existingBranch(k) {
  const refs = ["claude", "sunny"]
    .map((owner) => {
      const prefix = `${owner}/m${milestone}-part${k}-`;
      return git(["for-each-ref", "--format=%(refname)", `refs/heads/${prefix}*`, `refs/remotes/origin/${prefix}*`]);
    })
    .filter(Boolean)
    .join("\n");
  const names = [...new Set(refs.split("\n").filter(Boolean).map((r) => r.replace(/^refs\/(?:heads|remotes\/origin)\//, "")))];
  if (names.length > 1) fail(`part ${k} has more than one branch: ${names.join(", ")}`);
  return names[0] ?? null;
}

/** The decomposition map's row for part `k`, as cells, else null. */
function mapRow(k) {
  const at = lines.findIndex((l) => l.trim() === "## Subagent decomposition map");
  if (at === -1) return null;
  for (let i = at + 1; i < lines.length && !/^#{1,3} /.test(lines[i]); i += 1) {
    if (!lines[i].trim().startsWith("|")) continue;
    const row = lines[i].trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());
    if (Number(/^(\d+)\b/.exec(row[0])?.[1]) === k && row.length === 8) return row;
  }
  return null;
}

const row = mapRow(part);

/** The branch part `k` will have: the map's, else from its heading. */
function plannedBranch(k) {
  const named = mapRow(k)?.[5].match(new RegExp(`(?:claude|sunny)/m${milestone}-part${k}-[a-z0-9-]+`))?.[0];
  if (named) return named;
  const line = lines.find((l) => new RegExp(`^### Part ${k}:`).test(l));
  if (!line) fail(`${plan.where} has no "### Part ${k}:" section to stack on`);
  return `claude/m${milestone}-part${k}-${slug(line)}`;
}

/** The base the map implies: the last dependency in integration order, or main. */
function mapBase() {
  if (!row) return null;
  const head = row[4].split(";")[0].trim();
  const deps = /^none\b/i.test(head) ? [] : [...head.matchAll(/\d+/g)].map((m) => Number(m[0]));
  if (deps.length === 0) return "main";
  const orderLine = lines.find((l) => l.includes("**Integration order:**")) ?? "";
  const order = [...(orderLine.split("**Integration order:**")[1]?.matchAll(/\d+/g) ?? [])].map((m) =>
    Number(m[0]),
  );
  const last = deps.sort((a, b) => order.indexOf(a) - order.indexOf(b)).at(-1);
  return existingBranch(last) ?? plannedBranch(last);
}

const existing = existingBranch(part);
const branch = existing ?? plannedBranch(part);
const base =
  flags.base ?? mapBase() ?? (part > 1 ? (existingBranch(part - 1) ?? plannedBranch(part - 1)) : "main");

// Backticked words that are paths: a directory, or a file by its extension.
const PATH = /^\.?[\w@-][\w.@-]*(?:\/[\w.@-]+)*(?:\/|\.(?:rs|mjs|md|ron|sh|yml|toml|json))$/;
const files = [
  ...new Set(
    [row?.[2] ?? "", heading, ...body]
      .join("\n")
      .match(/`[^`\n]+`/g)
      ?.map((s) => s.slice(1, -1).split(" ")[0])
      .filter((s) => PATH.test(s)) ?? [],
  ),
];
if (files.length === 0) fail(`"${heading}" names no file in ${plan.where}`);

/** A "Red first:" or "Done:" bullet or paragraph, with the lines that carry it on. */
function bullet(label) {
  const re = new RegExp(`^(?:- )?${label}:\\s*(.*)$`);
  for (let i = 0; i < body.length; i += 1) {
    const m = re.exec(body[i]);
    if (!m) continue;
    const out = [m[1]];
    for (let j = i + 1; j < body.length && /^(?![-#|])\s*\S/.test(body[j]); j += 1) out.push(body[j]);
    return out.map((l) => l.trim()).join(" ").trim();
  }
  return null;
}

const out = [`Plan: ${plan.where}, "${heading}". Read it first.`, `Base: ${base}`, `Branch: ${branch}`];
if (row)
  out.push(
    `Decomposition: owner ${row[1]}; contracts ${row[3]}; depends on ${row[4]}; ` +
      `worktree ${row[5]}; acceptance ${row[6]}; context ${row[7]}. ` +
      "Files owned are exclusive; shared files are coordinator-sequenced, so report one instead of editing it.",
  );

if (flags.fix) {
  if (!existing) fail(`part ${part} has no branch to fix (claude/m${milestone}-part${part}-* or sunny/m${milestone}-part${part}-*)`);
  if (!existsSync(flags.fix)) fail(`no findings file at ${flags.fix}`);
  let head;
  try {
    head = git(["rev-parse", "--verify", `refs/remotes/origin/${existing}`]);
  } catch {
    head = git(["rev-parse", "--verify", `refs/heads/${existing}`]);
  }
  out.push(`Head: ${head}`, `Findings: ${resolve(flags.fix)}`);
} else if (existing) {
  fail(`${existing} already exists; a follow-up needs --fix <findings file>`);
}

// The hook does not read `a/b/` as a path, so a directory drops its last slash.
out.push(`Files: ${files.map((f) => f.replace(/(?<=\/[^/]+)\/$/, "")).join(", ")}`);
out.push(`Red first: ${bullet("Red first") ?? "not named by the plan; write the test that fails without this change"}`);
const done = bullet("Done");
out.push(
  `Done means: ${
    flags.fix
      ? "every finding in the file is fixed or answered, and the fix is merged up into the parts above"
      : `everything under "${heading}" in the plan is true, its tests were each seen failing first, the branch is pushed and a draft PR on ${base} is open`
  }.${done && !flags.fix ? ` The plan adds: ${done}` : ""}`,
);
console.log(out.join("\n"));
