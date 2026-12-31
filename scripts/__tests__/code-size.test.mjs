import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { CAP, judge, measure, productionLines, staleGrandfathered } from "../code-size.mjs";

function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "wb-size-"));
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  }
  return root;
}

const lines = (n) => "fn x() {}\n".repeat(n);

test("production lines stop at the test module", () => {
  assert.equal(productionLines("a\nb\n#[cfg(test)]\nmod tests {}\n"), 2);
  assert.equal(productionLines("a\nb\n"), 2);
  assert.equal(productionLines(""), 0);
});

test("sibling test files never count, and packages are found under crates and apps", () => {
  const root = repo({
    "crates/sim/src/lib.rs": lines(3),
    "crates/sim/src/lib_tests.rs": lines(900),
    "apps/batch/src/main.rs": lines(2),
    "crates/sim/tests/golden.rs": lines(900),
  });
  assert.deepEqual(measure(root, {}).map((r) => [r.rel, r.lines]), [
    ["crates/sim/src/lib.rs", 3],
    ["apps/batch/src/main.rs", 2],
  ]);
});

test("over the cap fails, near it only warns", () => {
  const { failures, warnings } = judge([
    { rel: "a.rs", lines: CAP + 1 },
    { rel: "b.rs", lines: 510 },
    { rel: "c.rs", lines: 509 },
  ]);
  assert.equal(failures.length, 1);
  assert.match(failures[0], /a\.rs/);
  assert.deepEqual(warnings.map((w) => w.slice(0, 4)), ["b.rs"]);
});

test("a grandfathered file may neither grow nor shrink without the entry moving", () => {
  const at = judge([{ rel: "a.rs", lines: 900, grandfathered: 900 }]);
  assert.deepEqual(at.failures, []);
  assert.equal(at.warnings.length, 1);
  assert.match(judge([{ rel: "a.rs", lines: 901, grandfathered: 900 }]).failures[0], /over its grandfathered/);
  assert.match(judge([{ rel: "a.rs", lines: 899, grandfathered: 900 }]).failures[0], /lower or remove/);
});

test("a grandfathered entry whose file is gone is stale", () => {
  assert.deepEqual(staleGrandfathered([{ rel: "a.rs" }], { "a.rs": 900, "b.rs": 800 }), ["b.rs"]);
});
