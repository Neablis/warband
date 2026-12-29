// The decisions `.github/workflows/ci.yml` makes about a pull request as a
// whole. Tested by `scripts/__tests__/ci-gate.test.mjs`.
//
// 1. `changes`: what does this PR need? The workflow always starts, and the real
//    jobs read these answers in their `if:` and skip. A path filter would stop
//    the workflow from starting, and then `ci-ok` never reports.
//      scripts  anything that is not prose
//      rust     anything that is not prose or a plain process script
//      deps     the lockfile, a manifest, deny.toml or ci.yml, which holds `deny`
//
// 2. `verdict`: `ci-ok`, the one check to read, and the one to require if `main`
//    is ever protected. It reads the jobs' results rather than the run's colour,
//    because a skipped job leaves a run green. It FAILS CLOSED: a job that was
//    asked for and skipped is as bad as one that failed.
//
// 3. `budget`: says how long the workspace job took against its budget.
//
// CLI: `changes` reads changed paths on stdin and prints `name=true|false` per
// answer; `verdict` reads `toJSON(needs)` from NEEDS and exits 1 on a no;
// `budget` reads the job's start, in epoch seconds, from STARTED.

import { appendFileSync, readFileSync, readdirSync } from "node:fs";
import { join, posix } from "node:path";
import { pathToFileURL } from "node:url";

/** Minutes the `workspace` job should fit in. Over it warns; `timeout-minutes` is what fails. */
export const WORKSPACE_BUDGET_MINUTES = 15;

// `*.md` counts at the root and inside crates/ and apps/ only: content/ may hold
// data the game reads. AGENTS.md's Tier 1 uses the same set.
const PROSE = [/^docs\//, /^\.agents\//, /^\.claude\//, /^[^/]+\.md$/, /^\.github\/.*\.md$/, /^(crates|apps)\/.*\.md$/];

// Process tools no Rust job runs. The gate itself and shell scripts are not
// here: CI builds with them.
const PLAIN_SCRIPT = /^scripts\/(?!ci-gate\.mjs$).*\.mjs$/;

const DEPENDENCIES = /(^|\/)Cargo\.(toml|lock)$|^deny\.toml$|^\.github\/workflows\/ci\.yml$/;

// Which answer asks for which job. A job missing from here must always succeed.
const ASKED_BY = { scripts: "scripts", sim: "rust", workspace: "rust", deny: "deps" };

/** True when `path` is prose, going by its name alone. */
export function isProse(path) {
  return PROSE.some((pattern) => pattern.test(path));
}

/**
 * The files that Rust under `root` compiles in, as repo paths. Holds "*" when
 * an include's path is built by a macro and cannot be read here. Generated code
 * in OUT_DIR is left out: it is not a file of the repo.
 */
export function includedByRust(root) {
  const found = new Set();
  const walk = (dir) => {
    let entries;
    try {
      entries = readdirSync(join(root, dir), { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      const path = `${dir}/${entry.name}`;
      if (entry.isDirectory()) walk(path);
      else if (path.endsWith(".rs")) {
        const source = readFileSync(join(root, path), "utf8");
        for (const call of source.matchAll(/\binclude(?:_str|_bytes)?!\s*[([{]\s*/g)) {
          const rest = source.slice(call.index + call[0].length);
          const literal = /^"([^"]*)"/.exec(rest)?.[1];
          if (literal !== undefined) found.add(posix.join(dir, literal));
          else if (!/^concat!\s*\(\s*env!\s*\(\s*"OUT_DIR"/.test(rest)) found.add("*");
        }
      }
    }
  };
  walk("crates");
  walk("apps");
  return found;
}

/** What the changed `paths` need: `{ scripts, rust, deps }`. Anything unrecognised needs a build. */
export function classify(paths, included = new Set()) {
  const prose = (path) => isProse(path) && !included.has(path) && !included.has("*");
  const code = paths.filter((path) => !prose(path));
  return {
    scripts: code.length > 0,
    rust: code.some((path) => !PLAIN_SCRIPT.test(path)),
    deps: code.some((path) => DEPENDENCIES.test(path)),
  };
}

/** `{ ok, reason }` for a run, from `toJSON(needs)`. */
export function verdict(needs) {
  const { changes, ...jobs } = needs;
  if (changes?.result !== "success") return { ok: false, reason: `changes did not succeed (${changes?.result ?? "missing"})` };
  const asked = changes.outputs ?? {};
  for (const answer of new Set(Object.values(ASKED_BY))) {
    if (asked[answer] !== "true" && asked[answer] !== "false") {
      return { ok: false, reason: `changes reported no answer (${answer}=${JSON.stringify(asked[answer])})` };
    }
  }
  const missing = Object.keys(ASKED_BY).filter((name) => !(name in jobs));
  if (missing.length > 0) return { ok: false, reason: `jobs not judged: ${missing.join(", ")}` };
  const bad = Object.keys(jobs).filter((name) => {
    const { result } = jobs[name];
    const mayBeSkipped = asked[ASKED_BY[name]] === "false";
    return result !== "success" && !(mayBeSkipped && result === "skipped");
  });
  if (bad.length > 0) return { ok: false, reason: `not passed: ${bad.map((name) => `${name}=${jobs[name].result}`).join(", ")}` };
  const ran = Object.keys(jobs).filter((name) => jobs[name].result === "success");
  return { ok: true, reason: ran.length > 0 ? `passed: ${ran.join(", ")}` : "prose only, nothing to run" };
}

/** The summary line for a job that took `seconds`, and whether that is over the budget. */
export function budgetReport(seconds, minutes = WORKSPACE_BUDGET_MINUTES) {
  const took = `${Math.floor(seconds / 60)}m${String(Math.floor(seconds % 60)).padStart(2, "0")}s`;
  return { over: seconds > minutes * 60, line: `workspace job took ${took}, budget ${minutes} min` };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const mode = process.argv[2];
  if (mode === "changes") {
    const paths = readFileSync(0, "utf8").split("\n").filter(Boolean);
    for (const [name, value] of Object.entries(classify(paths, includedByRust(process.cwd())))) console.log(`${name}=${value}`);
  } else if (mode === "verdict") {
    const needs = JSON.parse(process.env.NEEDS ?? "{}");
    for (const [name, job] of Object.entries(needs)) console.log(`${name}: ${job.result}`);
    const result = verdict(needs);
    console.log(result.reason);
    process.exit(result.ok ? 0 : 1);
  } else if (mode === "budget") {
    const { over, line } = budgetReport(Date.now() / 1000 - Number(process.env.STARTED));
    console.log(over ? `::warning title=CI time budget::${line}` : line);
    if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${line}${over ? " (over budget)" : ""}\n`);
  } else {
    console.error("usage: ci-gate.mjs changes|verdict|budget");
    process.exit(2);
  }
}
