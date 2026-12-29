#!/usr/bin/env node
// The wall around `crates/sim` (AGENTS.md, invariants 1 and 4):
//   - no Bevy, in its manifest or its source;
//   - no wall clock, and no randomness outside src/dice.rs. Either one makes
//     the same seed give a different fight.
//
// It reads text, so it needs no Rust toolchain. A dependency that pulls Bevy
// in behind it is caught by the `cargo tree` step in CI.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const SOURCE_RULES = [
  { re: /\bbevy\w*\b/, why: "sim must not use Bevy" },
  { re: /\b(?:Instant|SystemTime)\b/, why: "sim must not read the clock; count steps" },
  { re: /\brand(?:_\w+)?::|\bthread_rng\b|\bgetrandom\b/, why: "only dice.rs may use randomness", except: "dice.rs" },
];

function rustFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name);
    return e.isDirectory() ? rustFiles(path) : e.name.endsWith(".rs") ? [path] : [];
  });
}

/** Every breach under `root`, as `file:line: why`. Empty when there is no sim crate yet. */
export function breaches(root) {
  const manifest = join(root, "crates/sim/Cargo.toml");
  if (!existsSync(manifest)) return [];
  const found = [];
  const scan = (path, rules, comment) => {
    readFileSync(path, "utf8").split("\n").forEach((line, i) => {
      const code = line.split(comment)[0];
      for (const rule of rules) {
        if (rule.except && path.endsWith(`/${rule.except}`)) continue;
        if (rule.re.test(code)) found.push(`${path.slice(root.length + 1)}:${i + 1}: ${rule.why}`);
      }
    });
  };
  scan(manifest, [SOURCE_RULES[0]], "#");
  const src = join(root, "crates/sim/src");
  if (existsSync(src)) for (const file of rustFiles(src)) scan(file, SOURCE_RULES, "//");
  return found;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = breaches(process.cwd());
  for (const line of found) console.error(line);
  if (found.length > 0) process.exit(1);
  console.log("sim wall OK");
}
