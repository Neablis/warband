// Tests for scripts/terrain-measure.mjs: the flags are the M8
// exit bar, so a report that fails it must say so by name, and a
// report that passes must not cry wolf.

import { test } from "node:test";
import assert from "node:assert/strict";

import { formatReport, terrainFlags } from "../terrain-measure.mjs";

function arm(blue, red, draws = 0) {
  const fights = 20;
  return {
    blue_wins: Math.round(blue * fights),
    red_wins: Math.round(red * fights),
    draws,
    blue_rate: blue,
    red_rate: red,
    median_seconds: 60,
    stuck_per_fight: 0.5,
    crossings: 10,
    cover_orders: 4,
    avoid_orders: 2,
  };
}

function report(rows) {
  return {
    fights: 20,
    seed: 1,
    validity: { sampled: 1000, valid: 1000, rerolls: 2, reroll_max: 1, rejections: {} },
    archetypes: rows,
    perf500: {
      flat: { steps: 600, mean_ms: 30, p50_ms: 28, p99_ms: 60, max_ms: 70 },
      terrain: { steps: 600, mean_ms: 39, p50_ms: 41, p99_ms: 75, max_ms: 80 },
      overlay_entries: 34,
    },
  };
}

const sound = () =>
  report([
    { name: "river_bridge", commanded: arm(0.45, 0.4, 3), naive_blue: arm(0.05, 0.9, 1) },
    { name: "forest", commanded: arm(0.4, 0.45, 3), naive_blue: arm(0.1, 0.85, 1) },
  ]);

test("a sound report raises no flags and prints its table", () => {
  assert.deepEqual(terrainFlags(sound()), []);
  const text = formatReport(sound());
  assert.match(text, /river_bridge\s+45% \/ {2}40%/);
  assert.match(text, /validity: 1000\/1000/);
  assert.match(text, /1\.30x flat/);
  assert.doesNotMatch(text, /!!/);
});

test("an impossible side and a crossing that does not pay are named", () => {
  const broken = report([
    { name: "river_bridge", commanded: arm(0.05, 0.9, 1), naive_blue: arm(0.1, 0.85, 1) },
    { name: "cavern", commanded: arm(0.85, 0.05, 2), naive_blue: arm(0, 1) },
  ]);
  broken.validity.valid = 999;
  const flags = terrainFlags(broken).join("\n");
  assert.match(flags, /validity: 999\/1000/);
  assert.match(flags, /river_bridge: a side under 15%/);
  assert.match(flags, /river_bridge: commanded blue 5% does not beat naive blue 10%/);
  assert.match(flags, /cavern: a side under 15%/);
  assert.match(formatReport(broken), /!!/);
});
