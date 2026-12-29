#!/usr/bin/env node
// Lints reach a package only through its own `[lints] workspace = true`, so a
// new package without it would pass `unwrap`, `panic` and `unsafe` in silence.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

function inherits(manifest) {
  let table = "";
  return manifest.split("\n").some((raw) => {
    const line = raw.split("#")[0].trim();
    if (line.startsWith("[")) table = line;
    else if (table === "[lints]") return /^workspace\s*=\s*true$/.test(line);
    else if (table === "") return /^lints\.workspace\s*=\s*true$/.test(line);
    return false;
  });
}

/** The manifests under `root`'s crates/ and apps/ that do not take the workspace lints. */
export function unlinted(root) {
  return ["apps", "crates"]
    .filter((group) => existsSync(join(root, group)))
    .flatMap((group) => readdirSync(join(root, group)).map((name) => `${group}/${name}/Cargo.toml`))
    .filter((path) => existsSync(join(root, path)) && !inherits(readFileSync(join(root, path), "utf8")))
    .sort();
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = unlinted(process.cwd());
  for (const path of found) console.error(`${path}: add \`[lints]\` with \`workspace = true\``);
  if (found.length > 0) process.exit(1);
  console.log("workspace lints OK");
}
