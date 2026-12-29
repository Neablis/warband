import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { breaches } from "../check-sim-wall.mjs";

function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "wb-sim-"));
  for (const [rel, text] of Object.entries({ "crates/sim/Cargo.toml": '[package]\nname = "sim"\n', ...files })) {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  }
  return root;
}

test("no sim crate yet is not a breach", () => {
  assert.deepEqual(breaches(mkdtempSync(join(tmpdir(), "wb-sim-none-"))), []);
});

test("Bevy is refused in the manifest and in nested source, with the line", () => {
  assert.deepEqual(breaches(repo({ "crates/sim/Cargo.toml": '[dependencies]\nbevy_math = "0.20"\n' })), [
    "crates/sim/Cargo.toml:2: sim must not use Bevy",
  ]);
  assert.deepEqual(breaches(repo({ "crates/sim/src/ai/mod.rs": "use bevy::prelude::*;\n" })), [
    "crates/sim/src/ai/mod.rs:1: sim must not use Bevy",
  ]);
});

test("the clock is refused everywhere; randomness only outside dice.rs", () => {
  const found = breaches(
    repo({
      "crates/sim/src/dice.rs": "use rand_chacha::ChaCha8Rng;\n",
      "crates/sim/src/combat.rs": "use rand_chacha::ChaCha8Rng;\nlet t = Instant::now();\n",
    }),
  );
  assert.deepEqual(found, [
    "crates/sim/src/combat.rs:1: only dice.rs may use randomness",
    "crates/sim/src/combat.rs:2: sim must not read the clock; count steps",
  ]);
});

test("a comment that mentions Bevy is not a breach", () => {
  assert.deepEqual(breaches(repo({ "crates/sim/src/lib.rs": "// Never depend on bevy here.\nmod instant_hits;\n" })), []);
});
