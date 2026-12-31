#!/usr/bin/env node
// Every check that needs no Rust toolchain: `node scripts/lint.mjs`.
// Seconds long, so it is the one thing always worth running before a push.

import { spawnSync } from "node:child_process";

const CHECKS = [
  ["check-records.mjs"],
  ["check-plan-decomposition.mjs"],
  ["check-sim-wall.mjs"],
  ["check-layer-walls.mjs"],
  ["check-workspace-lints.mjs"],
  ["code-size.mjs"],
  ["surface-size.mjs", "--check"],
];

let failed = false;
for (const [script, ...args] of CHECKS) {
  const path = new URL(script, import.meta.url).pathname;
  if (spawnSync(process.execPath, [path, ...args], { stdio: "inherit" }).status !== 0) failed = true;
}
process.exit(failed ? 1 : 0);
