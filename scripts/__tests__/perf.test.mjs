// Tests for the comparisons in scripts/perf.mjs, on made-up numbers.
//
// The failure that matters is a verdict that reads the wrong way round, or one
// that claims a speed change the numbers do not show.

import { test } from "node:test";
import assert from "node:assert/strict";

import { compareCounts, compareTimes, outcome, parseCallgrind } from "../perf.mjs";

test("the count is read from a callgrind file, and a file without one gives nothing", () => {
  assert.equal(parseCallgrind("events: Ir\nfn=(1) main\nsummary: 123456\n"), 123456);
  assert.equal(parseCallgrind("events: Ir\ntotals: 42\n"), 42);
  assert.equal(parseCallgrind("events: Ir\n"), null);
});

test("fewer instructions is fewer, more is more, and a hair is neither", () => {
  assert.equal(compareCounts(1000, 750).verdict, "fewer");
  assert.equal(compareCounts(1000, 750).change, -0.25);
  assert.equal(compareCounts(1000, 1100).verdict, "more");
  assert.equal(compareCounts(100_000, 100_400).verdict, "about the same");
  assert.equal(compareCounts(100_000, 99_600).verdict, "about the same");
});

test("a missing count is an error, not a change of -100%", () => {
  assert.throws(() => compareCounts(1000, null), /no count/);
});

test("times whose spreads overlap are not called faster or slower", () => {
  assert.equal(compareTimes([2.0, 2.2, 2.1], [1.0, 1.1, 1.05]).verdict, "faster");
  assert.equal(compareTimes([1.0, 1.1, 1.05], [2.0, 2.2, 2.1]).verdict, "slower");
  assert.equal(compareTimes([2.0, 2.2, 2.4], [1.5, 1.6, 2.1]).verdict, "cannot tell");
});

test("how fast a build ran is not taken for a different fight", () => {
  const report = (wins, rate) => `blue wins   ${wins}\nfights/second   ${rate}\n`;
  assert.equal(outcome(report(20, 900)), outcome(report(20, 1400)));
  assert.notEqual(outcome(report(20, 900)), outcome(report(21, 900)));
});
