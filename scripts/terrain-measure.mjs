#!/usr/bin/env node
// Measure the M8 terrain archetypes (part 7).
//
//   node scripts/terrain-measure.mjs [--fights 20] [--seed 1] [--json]
//
// Build the binary first: cargo build --release -p batch
// Timing is only worth reading run alone, in release (AGENTS.md).
//
// What it measures, through `batch --terrain`, per archetype on a
// fresh generated field a seed, symmetric companies deployed in
// the generator's zones, holding the generated objective:
//   commanded    both sides under the AI commander, deciding on
//                the same snapshot each tick
//   naive blue   blue holds as deployed, red commanded — the arm
//                that says whether reading the ground pays
// Orientation alternates by seed parity (deploy zones and spawn
// order flip together): flat mirror fights favour the east /
// later-spawned side (KI-20261231-b), and archetype rates must
// read the ground, not that asymmetry.
// Plus generator validity over 1000 sampled specs, and the
// 500-soldier step cost flat against river_bridge terrain.
//
// The flags are the milestone's exit bar, not decoration: a side
// under 15% commanded is a generator/scenario bug until proven
// otherwise, and on the river archetypes the commanded side must
// beat the naive one — that is the crossing decision paying.

import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

export const RIVER_ARCHETYPES = ["river_bridge", "river_ford"];

/** The ways a terrain report fails its bar. Empty means it holds. */
export function terrainFlags(report) {
  const flags = [];
  const { validity } = report;
  if (validity.valid < validity.sampled) {
    flags.push(
      `validity: ${validity.valid}/${validity.sampled} sampled specs valid — ` +
        "a refused spec is a generator bug, not a re-roll",
    );
  }
  for (const row of report.archetypes) {
    const { blue_rate: blue, red_rate: red } = row.commanded;
    if (blue < 0.15 || red < 0.15) {
      flags.push(
        `${row.name}: a side under 15% commanded ` +
          `(blue ${pct(blue)}, red ${pct(red)}) — generator/scenario bug until proven otherwise`,
      );
    }
    if (
      RIVER_ARCHETYPES.includes(row.name) &&
      blue <= row.naive_blue.blue_rate
    ) {
      flags.push(
        `${row.name}: commanded blue ${pct(blue)} does not beat naive blue ` +
          `${pct(row.naive_blue.blue_rate)} — the crossing decision is not paying`,
      );
    }
  }
  return flags;
}

function pct(rate) {
  return `${Math.round(rate * 100)}%`;
}

/** The report as a table a person can argue with. */
export function formatReport(report) {
  const lines = [
    `terrain measure: ${report.fights} fights an archetype an arm from seed ${report.seed}`,
    "",
    `validity: ${report.validity.valid}/${report.validity.sampled} sampled specs valid, ` +
      `${report.validity.rerolls} re-rolls (max ${report.validity.reroll_max} a spec)`,
  ];
  const refused = Object.entries(report.validity.rejections)
    .filter(([, count]) => count > 0)
    .map(([reason, count]) => `${reason} x${count}`);
  if (refused.length > 0) lines.push(`  refused rolls: ${refused.join(", ")}`);
  lines.push(
    "",
    "archetype      commanded blue/red/draw   naive blue   median  stuck/fight  terrain orders (cross/cover/avoid)",
  );
  for (const row of report.archetypes) {
    const c = row.commanded;
    const draws = c.draws / Math.max(1, c.blue_wins + c.red_wins + c.draws);
    lines.push(
      `${row.name.padEnd(15)}${pct(c.blue_rate).padStart(4)} / ${pct(c.red_rate).padStart(4)} / ` +
        `${pct(draws).padStart(4)}        ${pct(row.naive_blue.blue_rate).padStart(4)}        ` +
        `${String(Math.round(c.median_seconds)).padStart(5)}s  ` +
        `${c.stuck_per_fight.toFixed(2).padStart(6)}       ` +
        `${c.crossings + row.naive_blue.crossings}/` +
        `${c.cover_orders + row.naive_blue.cover_orders}/` +
        `${c.avoid_orders + row.naive_blue.avoid_orders}`,
    );
  }
  const { flat, terrain, overlay_entries: overlay } = report.perf500;
  const ratio = flat.mean_ms > 0 ? terrain.mean_ms / flat.mean_ms : 0;
  lines.push(
    "",
    `perf 500 (${terrain.steps} steps, commanders both sides): ` +
      `flat mean ${flat.mean_ms.toFixed(3)}ms p50 ${flat.p50_ms.toFixed(3)} ` +
      `p99 ${flat.p99_ms.toFixed(3)} max ${flat.max_ms.toFixed(3)}; ` +
      `river_bridge terrain mean ${terrain.mean_ms.toFixed(3)}ms ` +
      `p50 ${terrain.p50_ms.toFixed(3)} p99 ${terrain.p99_ms.toFixed(3)} ` +
      `max ${terrain.max_ms.toFixed(3)} (${ratio.toFixed(2)}x flat); ` +
      `overlay entries at end ${overlay}`,
  );
  const flags = terrainFlags(report);
  if (flags.length > 0) {
    lines.push("", ...flags.map((flag) => `  !! ${flag}`));
  }
  return lines.join("\n");
}

function main(argv) {
  let fights = 20;
  let seed = 1;
  let json = false;
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i] === "--fights") fights = Number(argv[++i]);
    else if (argv[i] === "--seed") seed = Number(argv[++i]);
    else if (argv[i] === "--json") json = true;
    else {
      console.error(`unknown argument: ${argv[i]}`);
      process.exit(2);
    }
  }
  const bin = join(ROOT, "target/release/batch");
  if (!existsSync(bin)) {
    console.error("build first: cargo build --release -p batch");
    process.exit(2);
  }
  const out = execFileSync(
    bin,
    ["--terrain", "--fights", String(fights), "--seed", String(seed), "--format", "json"],
    { cwd: ROOT, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
  );
  const report = JSON.parse(out);
  console.log(json ? JSON.stringify(report, null, 2) : formatReport(report));
  if (terrainFlags(report).length > 0) process.exit(1);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2));
}
