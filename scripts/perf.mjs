#!/usr/bin/env node
// Is this tree faster or slower than a base? `node scripts/perf.mjs <base>`.
//
// Both are built here, in this session, because a time or a count from another
// machine means nothing. Where valgrind runs, instructions are counted: a busy
// machine does not move a count, but it misses memory and thread effects, so it
// finds a slowdown and does not prove a speed. Elsewhere (Apple Silicon) the two
// are timed in turn and the spread is printed.

import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** Few fights to count, as callgrind is slow; many to time, so a run can be measured. */
const FIGHTS = [
  { scenario: "duel", count: 40, time: 4000 },
  { scenario: "champion-v-twenty", count: 4, time: 400 },
];
/** Counts closer than this are the same: program start and file reading move a little. */
const SAME = 0.005;
const RUNS = 5;

/** What `batch` printed about the fights, without how fast it got through them. */
export function outcome(stdout) {
  return stdout
    .split("\n")
    .filter((line) => !line.startsWith("fights/second"))
    .join("\n");
}

/** The instructions a callgrind output file counted, or null if it says nothing. */
export function parseCallgrind(text) {
  const match = /^(?:summary|totals):\s+(\d+)/m.exec(text);
  return match ? Number(match[1]) : null;
}

const percent = (change) => `${change > 0 ? "+" : ""}${(change * 100).toFixed(1)}%`;

/** `change` is head against base: -0.25 is a quarter fewer instructions. */
export function compareCounts(base, head) {
  if (!(base > 0 && head > 0)) throw new Error(`no count to compare: base ${base}, head ${head}`);
  const change = head / base - 1;
  const verdict = Math.abs(change) <= SAME ? "about the same" : change < 0 ? "fewer" : "more";
  return { change, verdict, text: `${base} -> ${head} instructions, ${percent(change)} (${verdict})` };
}

/** Lowest, middle and highest of some times. */
export function spread(times) {
  if (times.length === 0) throw new Error("no times to compare");
  const sorted = [...times].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  const median = sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
  return { min: sorted[0], median, max: sorted[sorted.length - 1] };
}

/** Times whose spreads overlap prove nothing, however the middles differ. */
export function compareTimes(base, head) {
  const [b, h] = [spread(base), spread(head)];
  const change = h.median / b.median - 1;
  const verdict = h.max < b.min ? "faster" : h.min > b.max ? "slower" : "cannot tell";
  const show = (s) => `${s.median.toFixed(2)} s (${s.min.toFixed(2)} to ${s.max.toFixed(2)})`;
  return { change, verdict, text: `${show(b)} -> ${show(h)}, ${percent(change)} (${verdict})` };
}

/** Builds `batch` from `tree` in release, and returns the program's path. */
function build(tree, target) {
  execFileSync("cargo", ["build", "--release", "-p", "batch"], {
    cwd: tree,
    env: { ...process.env, CARGO_TARGET_DIR: target },
    stdio: ["ignore", "inherit", "inherit"],
  });
  return join(target, "release", "batch");
}

/** Runs one build's fights from its own tree, so that it reads its own tuning. */
function fight(command, args, build, scenario, count) {
  const run = spawnSync(
    command,
    [...args, build.program, "--scenario", scenario, "--fights", String(count), "--seed", "1"],
    { cwd: build.tree, encoding: "utf8" },
  );
  if (run.status !== 0) throw new Error(`${scenario} failed in ${build.tree}:\n${run.stderr ?? run.error}`);
  return outcome(run.stdout);
}

function count(build, scenario, fights, scratch) {
  const out = join(scratch, "callgrind.out");
  const results = fight("valgrind", ["--tool=callgrind", `--callgrind-out-file=${out}`], build, scenario, fights);
  return { results, instructions: parseCallgrind(readFileSync(out, "utf8")) };
}

function time(build, scenario, fights) {
  const start = process.hrtime.bigint();
  const results = fight("env", [], build, scenario, fights);
  return { results, seconds: Number(process.hrtime.bigint() - start) / 1e9 };
}

function main(base) {
  const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
  const root = git("rev-parse", "--show-toplevel");
  const sha = git("rev-parse", "--verify", `${base}^{commit}`);
  const counting = spawnSync("valgrind", ["--version"]).status === 0;
  const scratch = mkdtempSync(join(tmpdir(), "perf-"));
  const tree = join(scratch, "base");
  git("worktree", "add", "--quiet", "--detach", tree, sha);
  try {
    const before = { tree, program: build(tree, join(root, "target", "perf-base")) };
    const after = { tree: root, program: build(root, join(root, "target", "perf-head")) };
    console.log(`\nmachine: ${cpus()[0]?.model ?? "unknown"}, ${cpus().length} cores, ${process.platform}`);
    console.log(`base ${sha.slice(0, 7)} against this tree at ${git("rev-parse", "--short", "HEAD")}`);
    for (const { scenario, count: few, time: many } of FIGHTS) {
      let same = true;
      let line;
      if (counting) {
        const b = count(before, scenario, few, scratch);
        const a = count(after, scenario, few, scratch);
        same = a.results === b.results;
        line = `${scenario}, ${few} fights: ${compareCounts(b.instructions, a.instructions).text}`;
      } else {
        const times = [[], []];
        // In turn, so that whatever else the machine does falls on both alike.
        for (let i = 0; i < RUNS; i += 1) {
          const b = time(before, scenario, many);
          const a = time(after, scenario, many);
          same &&= a.results === b.results;
          times[0].push(b.seconds);
          times[1].push(a.seconds);
        }
        line = `${scenario}, ${many} fights, ${RUNS} runs each: ${compareTimes(...times).text}`;
      }
      console.log(line);
      if (!same) console.log(`  warning: the two builds fought different ${scenario} fights, so this compares unlike work`);
    }
  } finally {
    git("worktree", "remove", "--force", tree);
    rmSync(scratch, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const base = process.argv[2];
  if (!base) {
    console.error("usage: node scripts/perf.mjs <base>");
    process.exit(2);
  }
  main(base);
}
