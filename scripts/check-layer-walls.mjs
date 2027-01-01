#!/usr/bin/env node
// The layer walls from docs/plans/2026-12-30-architecture-grounding.md:
//   - `view` reads sim data (Intent, Event, Caught) but runs no rules and
//     has no egui: panels are the sandbox's job, not the shared layer's.
//   - `batch` is headless: no Bevy, no egui, no view, in source or manifest.
//   - Sandbox UI modules read through `&Stage` and say what was asked for;
//     they hold no `ResMut<SimState>`, no `&mut Stage`, and mutate no world.
//
// This is a grep tripwire and grep is brittle: it strips `//` comments and
// matches names, so a rename, a re-export or a macro can walk past it. It
// catches the honest mistake on the day it is typed. The structural backstop
// is Cargo: view has no bevy_egui dependency and batch has no bevy or view
// dependency, so those walls fail to compile, not just to lint.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const RULE_EXECUTION = /\b(?:advance_stances|apply_commands|resolve_hits|regenerate)\b|\bai::(?:act|decide)\b/;

const RULES = [
  {
    where: "crates/view/src",
    checks: [
      { re: /\b(?:bevy_egui|egui)\b/, why: "view has no egui; panels belong to the sandbox" },
      { re: RULE_EXECUTION, why: "view runs no combat rules; read Intent/Event/Caught instead" },
    ],
  },
  {
    where: "apps/batch/src",
    checks: [{ re: /\b(?:bevy|bevy_egui|egui|view)::/, why: "batch is headless: no Bevy, no egui, no view" }],
  },
];

// The sandbox modules that draw panels. stage.rs and main.rs own mutation;
// these only read and ask.
const SANDBOX_UI = [
  "panel.rs",
  "panel/generate.rs",
  "panel/tuning.rs",
  "editor.rs",
  "many.rs",
  "controls.rs",
];
const UI_CHECKS = [
  { re: /ResMut<SimState>/, why: "a UI module holds no ResMut<SimState>; ask Stage to act" },
  { re: /&mut Stage\b|\bmut stage\b/, why: "a UI module takes &Stage, never &mut Stage" },
  { re: /\.world\.[A-Za-z_.]+\s*=[^=]|\.world\.[A-Za-z_.]*get_mut\b/, why: "a UI module does not mutate the world" },
];

function rustFiles(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name);
    return e.isDirectory() ? rustFiles(path) : e.name.endsWith(".rs") ? [path] : [];
  });
}

/** Every breach under `root`, as `file:line: why`. */
export function breaches(root) {
  const found = [];
  const scan = (path, checks) => {
    readFileSync(path, "utf8").split("\n").forEach((line, i) => {
      const code = line.split("//")[0];
      for (const { re, why } of checks) {
        if (re.test(code)) found.push(`${path.slice(root.length + 1)}:${i + 1}: ${why}`);
      }
    });
  };
  for (const { where, checks } of RULES) {
    for (const file of rustFiles(join(root, where))) {
      if (!file.endsWith("_tests.rs")) scan(file, checks);
    }
  }
  const batchManifest = join(root, "apps/batch/Cargo.toml");
  if (existsSync(batchManifest)) {
    scan(batchManifest, [{ re: /^\s*(?:bevy|bevy_egui|view)\b/, why: "batch is headless: no Bevy, no egui, no view" }]);
  }
  for (const name of SANDBOX_UI) {
    const path = join(root, "apps/sandbox/src", name);
    if (existsSync(path)) scan(path, UI_CHECKS);
  }
  return found;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = breaches(process.cwd());
  for (const line of found) console.error(line);
  if (found.length > 0) process.exit(1);
  console.log("layer walls OK");
}
