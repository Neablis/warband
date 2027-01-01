// Tests for scripts/chain-measure.mjs: the parse, the chain's shape,
// and the score. The failure that matters is a measure that reads a
// scenario wrong and still prints a confident table.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
  CHAIN,
  battleScore,
  chainProblems,
  gateArms,
  parseScenario,
} from "../chain-measure.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const shipped = () =>
  CHAIN.map((name) =>
    parseScenario(name, readFileSync(join(ROOT, "content/scenarios", `${name}.ron`), "utf8")),
  );

test("the shipped chain parses, overwhelms and escalates", () => {
  const scenarios = shipped();
  assert.deepEqual(chainProblems(scenarios), []);
  assert.deepEqual(
    scenarios.map((s) => [s.blue, s.red]),
    [
      [6, 14],
      [18, 36],
      [46, 97],
    ],
  );
  for (const s of scenarios) assert.equal(s.objective.kind, "HoldGround");
});

test("a chain that stops overwhelming or escalating is named", () => {
  const [first, second] = shipped();
  const even = { ...second, red: second.blue };
  assert.match(chainProblems([first, even]).join("\n"), /not overwhelming/);
  assert.match(chainProblems([second, first]).join("\n"), /does not escalate/);
  const noObjective = { ...first, objective: null };
  assert.match(chainProblems([noObjective]).join("\n"), /no HoldGround/);
});

test("the score rewards winning, prices blue dead, caps the exchange", () => {
  const clean = battleScore({ winRate: 1, blueDeadShare: 0, exchange: 9 });
  assert.equal(clean, 130);
  const bloody = battleScore({ winRate: 1, blueDeadShare: 1, exchange: 9 });
  assert.equal(bloody, 80);
  const lost = battleScore({ winRate: 0, blueDeadShare: 1, exchange: 0 });
  assert.equal(lost, -50);
  assert.ok(clean > bloody && bloody > lost);
});

test("the arms are read from the command seat, by name", () => {
  const report = {
    gate: [
      { arm: "all-on", seat: "archer", win_rate: 0.1 },
      { arm: "all-on", seat: "command", win_rate: 0.7 },
      { arm: "naive-baseline", seat: "command", win_rate: 0.2 },
      { arm: "committed-orders", seat: "command", win_rate: 0.6 },
    ],
  };
  const arms = gateArms(report);
  assert.equal(arms.commanded.win_rate, 0.7);
  assert.equal(arms.naive.win_rate, 0.2);
  assert.equal(arms.committed.win_rate, 0.6);
  assert.equal(gateArms({ gate: [] }).commanded, null);
});
