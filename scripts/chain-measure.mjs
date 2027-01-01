#!/usr/bin/env node
// Measure the M7 chain: three battles of overwhelming odds, escalating.
//
//   node scripts/chain-measure.mjs            parse the scenarios, print the plan
//   node scripts/chain-measure.mjs --run      also fight them (needs the batch binary)
//   node scripts/chain-measure.mjs --run --fights 100 --seed 1 --json
//
// Build the binary first, as win-matrix.mjs asks: cargo build --release -p batch
//
// What --run measures, per battle, on the same seeds, through the arms
// `batch --gate` already has (crates/sim/src/fun_gate.rs):
//   as-shipped   the scenario as written (blue holding), plain batch
//   commanded    gate arm all-on, command seat: a scripted commander
//                orders every blue squad to advance once, then lets the
//                decision stand. Crude on purpose — it is not Mitchell
//                and it does not adapt, so it understates a person.
//   naive        gate arm naive-baseline, command seat: blue shields
//                only face and guard, no orders anywhere on blue.
//   committed    gate arm committed-orders: re-issued orders at the
//                committed cadence, for the decision-count read.
// Win rate, blue dead share, casualty exchange and median seconds come
// from those arms; the chain score (below) folds casualties in.
//
// What it does NOT measure, said plainly rather than proxied silently:
//   AI commander adaptation latency — there is no AI commander and no
//   decision-log API in sim yet (enemy orders are scripted scenario
//   data), so there is nothing whose latency could be read. When one
//   lands, adaptation latency is: ticks from a trigger the commander
//   should answer (first contact, a flank entering the objective ring,
//   the ring becoming contested) to the first changed order for an
//   affected squad, read from its decision log. Until then this script
//   prints order_latency_ticks — the commitment latency the scripted
//   commander actually paid — labelled as that and nothing more.
//   Raw decision-log counts — batch's gate JSON exports rates
//   (command/override/adoption actions a minute) and executed order
//   changes per squad per fight, not the log itself. The rates are
//   printed as rates; no count is reconstructed from a median.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const CHAIN = [
  "chain-1-hold-the-ring",
  "chain-2-guard-the-archers",
  "chain-3-the-army",
];

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** One scenario file as the chain reads it: groups, objective, player. */
export function parseScenario(name, text) {
  const body = text
    .split("\n")
    .map((line) => line.replace(/\/\/.*$/, ""))
    .join("\n");
  const groups = [];
  const group =
    /\(id:\s*"([^"]+)",\s*side:\s*(Blue|Red),\s*count:\s*(\d+),\s*class:\s*(\w+)(?:,\s*levels:\s*\[([0-9,\s]+)\])?(?:,\s*order:\s*Some\((\w+)\))?/g;
  for (const m of body.matchAll(group)) {
    groups.push({
      id: m[1],
      side: m[2],
      count: Number(m[3]),
      class: m[4],
      levels: m[5] ? m[5].split(",").map((n) => Number(n.trim())) : [1],
      order: m[6] ?? null,
    });
  }
  const objective =
    /objective:\s*HoldGround\(center:\s*\(([^)]+)\),\s*radius:\s*([0-9.]+),\s*hold_steps:\s*(\d+)\)/.exec(
      body,
    );
  const player = /player:\s*Some\(\(group:\s*"([^"]+)",\s*slot:\s*(\d+)\)\)/.exec(body);
  const side = (which) =>
    groups.filter((g) => g.side === which).reduce((sum, g) => sum + g.count, 0);
  return {
    name,
    groups,
    blue: side("Blue"),
    red: side("Red"),
    objective: objective
      ? {
          kind: "HoldGround",
          center: objective[1].split(",").map((n) => Number(n.trim())),
          radius: Number(objective[2]),
          holdSteps: Number(objective[3]),
          holdSeconds: Number(objective[3]) / 60,
        }
      : null,
    player: player ? { group: player[1], slot: Number(player[2]) } : null,
  };
}

/** The chain's shape, or the ways it is broken. Empty means it holds. */
export function chainProblems(scenarios) {
  const problems = [];
  let lastTotal = 0;
  for (const s of scenarios) {
    if (s.groups.length === 0) problems.push(`${s.name}: no groups parsed`);
    if (!(s.blue > 0 && s.red > s.blue)) {
      problems.push(`${s.name}: not overwhelming odds (${s.blue} blue v ${s.red} red)`);
    }
    if (!s.objective) problems.push(`${s.name}: no HoldGround objective`);
    if (!s.player || !s.groups.some((g) => g.id === s.player.group)) {
      problems.push(`${s.name}: player group is not in the scenario`);
    }
    const total = s.blue + s.red;
    if (total <= lastTotal) {
      problems.push(`${s.name}: does not escalate (${total} fighters after ${lastTotal})`);
    }
    lastTotal = total;
  }
  return problems;
}

/**
 * One battle's chain score: winning is the point, blue casualties are
 * the price that carries into the next battle, and the exchange says
 * what the price bought. Exchange is capped so a bloodless rout does
 * not swamp the chain.
 */
export function battleScore({ winRate, blueDeadShare, exchange }) {
  return 100 * winRate - 50 * blueDeadShare + 10 * Math.min(exchange, 3);
}

/** The arms this script reads out of a `batch --gate` JSON report. */
export function gateArms(report) {
  const pick = (arm) =>
    report.gate.find((row) => row.arm === arm && row.seat === "command") ?? null;
  return {
    commanded: pick("all-on"),
    naive: pick("naive-baseline"),
    committed: pick("committed-orders"),
  };
}

function loadChain() {
  return CHAIN.map((name) =>
    parseScenario(name, readFileSync(join(ROOT, "content/scenarios", `${name}.ron`), "utf8")),
  );
}

function batch(args) {
  const bin = join(ROOT, "target/release/batch");
  if (!existsSync(bin)) {
    console.error("build first: cargo build --release -p batch");
    process.exit(2);
  }
  return JSON.parse(execFileSync(bin, args, { cwd: ROOT, encoding: "utf8" }));
}

function runChain(scenarios, fights, seed) {
  return scenarios.map((s) => {
    // The gate table is sixteen arms a battle and chain 3 is 136
    // fighters: say where the run has got to, on stderr, so a long
    // measure is legible and --json stdout stays clean.
    console.error(`${s.name}: as-shipped, then gate arms (${fights} fights each)`);
    const plain = batch([
      "--scenario", s.name, "--fights", String(fights), "--seed", String(seed),
      "--format", "json",
    ]);
    const gate = batch([
      "--scenario", s.name, "--fights", String(fights), "--seed", String(seed),
      "--gate", "--format", "json",
    ]);
    const arms = gateArms(gate);
    const scored = Object.fromEntries(
      Object.entries(arms).map(([arm, row]) => [
        arm,
        row && {
          winRate: row.win_rate,
          winRange: [row.win_low, row.win_high],
          blueDeadShare: row.blue_dead_share,
          blueCasualtiesPerFight: row.blue_dead_share * s.blue,
          exchange: row.exchange,
          medianSeconds: row.median_seconds,
          score: battleScore({
            winRate: row.win_rate,
            blueDeadShare: row.blue_dead_share,
            exchange: row.exchange,
          }),
          decisionRatesPerMinute: {
            command: row.command_actions_a_minute,
            overrides: row.overrides_a_minute,
            adoptions: row.adoptions_a_minute,
          },
          executedOrderChangesPerSquadPerFight: row.executed_order_changes,
          // Commitment latency the scripted commander paid. Not AI
          // commander adaptation latency: no such commander exists yet.
          orderLatencyTicks: row.order_latency_ticks,
        },
      ]),
    );
    return {
      scenario: s.name,
      blue: s.blue,
      red: s.red,
      asShippedWinRate: plain.runs[0].blue_wins.rate,
      arms: scored,
    };
  });
}

const pct = (rate) => (rate == null ? "-" : `${(rate * 100).toFixed(1)}%`);
const num = (value, places = 2) => (value == null ? "-" : value.toFixed(places));

function printPlan(scenarios) {
  console.log("The chain: three battles, overwhelming odds, escalating\n");
  for (const s of scenarios) {
    const byClass = (side) =>
      s.groups
        .filter((g) => g.side === side)
        .map((g) => `${g.count} ${g.class} L${g.levels.join("/")}`)
        .join(", ");
    console.log(
      `${s.name}: ${s.blue} blue (${byClass("Blue")}) v ${s.red} red (${byClass("Red")})`,
    );
    console.log(
      `  objective HoldGround centre (${s.objective.center.join(", ")}) ` +
        `radius ${s.objective.radius}, ${s.objective.holdSeconds}s uncontested; ` +
        `player ${s.player.group} slot ${s.player.slot}`,
    );
  }
  console.log(`
Arms per battle, same seeds (batch --gate): as-shipped hold,
commanded (scripted commander, one advance order, no adaptation),
naive (no orders, shields only guard), committed (re-issued orders).
Read: win rate, blue dead share and casualties a fight, exchange,
median seconds, decision rates a minute, executed order changes.
Chain score per battle = 100*win - 50*blue dead share + 10*min(exchange, 3);
the chain score is the sum over the three battles, per arm.

Not measured: AI commander adaptation latency (no AI commander or
decision-log API in sim yet; order_latency_ticks, the scripted
commander's commitment latency, is printed under its own name) and
raw decision-log counts (batch exports rates, not the log).
Run it: node scripts/chain-measure.mjs --run [--fights N] [--seed S] [--json]`);
}

function printRun(results, fights, seed) {
  console.log(`Chain measure: ${fights} fights a battle from seed ${seed}\n`);
  for (const r of results) {
    console.log(`${r.scenario}: ${r.blue} v ${r.red}, as-shipped blue win ${pct(r.asShippedWinRate)}`);
    for (const [arm, row] of Object.entries(r.arms)) {
      if (!row) continue;
      console.log(
        `  ${arm.padEnd(10)} win ${pct(row.winRate)} (${pct(row.winRange[0])} to ${pct(row.winRange[1])})` +
          `  blue dead ${pct(row.blueDeadShare)} (${num(row.blueCasualtiesPerFight, 1)}/fight)` +
          `  exchange ${num(row.exchange)}  median ${num(row.medianSeconds, 1)}s  score ${num(row.score, 1)}`,
      );
      console.log(
        `             decisions/min command ${num(row.decisionRatesPerMinute.command)}` +
          ` override ${num(row.decisionRatesPerMinute.overrides)}` +
          ` adoption ${num(row.decisionRatesPerMinute.adoptions)};` +
          ` executed order changes/squad/fight ${num(row.executedOrderChangesPerSquadPerFight)};` +
          ` order latency ${num(row.orderLatencyTicks, 1)} ticks (commitment, not adaptation)`,
      );
    }
  }
  for (const arm of ["commanded", "naive", "committed"]) {
    const total = results.reduce((sum, r) => sum + (r.arms[arm]?.score ?? 0), 0);
    const dead = results.reduce(
      (sum, r) => sum + (r.arms[arm]?.blueCasualtiesPerFight ?? 0),
      0,
    );
    console.log(
      `chain score ${arm}: ${num(total, 1)} (blue casualties a chain: ${num(dead, 1)})`,
    );
  }
  console.log(
    "AI commander adaptation latency: not measured — no AI commander or decision-log API in sim yet.",
  );
}

function main(argv) {
  const options = { run: false, json: false, fights: 20, seed: 1 };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--run") options.run = true;
    else if (arg === "--json") options.json = true;
    else if (arg === "--fights") options.fights = Number(argv[++i]);
    else if (arg === "--seed") options.seed = Number(argv[++i]);
    else {
      console.error(`usage: chain-measure.mjs [--run] [--fights N] [--seed S] [--json]`);
      process.exit(2);
    }
  }
  if (!(options.fights > 0) || !(options.seed >= 0)) {
    console.error("--fights and --seed take numbers, fights above zero");
    process.exit(2);
  }
  const scenarios = loadChain();
  const problems = chainProblems(scenarios);
  if (problems.length > 0) {
    for (const problem of problems) console.error(problem);
    process.exit(1);
  }
  if (!options.run) {
    if (options.json) console.log(JSON.stringify({ scenarios }, null, 2));
    else printPlan(scenarios);
    return;
  }
  const results = runChain(scenarios, options.fights, options.seed);
  if (options.json) {
    console.log(
      JSON.stringify(
        {
          fights: options.fights,
          seed: options.seed,
          battles: results,
          chainScore: Object.fromEntries(
            ["commanded", "naive", "committed"].map((arm) => [
              arm,
              results.reduce((sum, r) => sum + (r.arms[arm]?.score ?? 0), 0),
            ]),
          ),
          notMeasured: [
            "AI commander adaptation latency: no AI commander or decision-log API in sim yet",
            "raw decision-log counts: batch --gate JSON exports rates, not the log",
          ],
        },
        null,
        2,
      ),
    );
  } else {
    printRun(results, options.fights, options.seed);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2));
}
