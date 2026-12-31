import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { breaches } from "../check-layer-walls.mjs";

function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "wb-layer-"));
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  }
  return root;
}

test("view may read Intent, Event and Caught, but not run rules or use egui", () => {
  const clean = repo({
    "crates/view/src/overlay.rs": "use sim::ai::Intent;\nuse sim::combat::{Caught, Event};\n",
  });
  assert.deepEqual(breaches(clean), []);
  const dirty = repo({
    "crates/view/src/draw.rs": "use bevy_egui::egui;\nfn f() { resolve_hits(); ai::decide(); }\n",
  });
  assert.deepEqual(breaches(dirty), [
    "crates/view/src/draw.rs:1: view has no egui; panels belong to the sandbox",
    "crates/view/src/draw.rs:2: view runs no combat rules; read Intent/Event/Caught instead",
  ]);
});

test("batch is headless in source and in its manifest", () => {
  const root = repo({
    "apps/batch/src/main.rs": "use view::SimState;\n",
    "apps/batch/Cargo.toml": "[dependencies]\nbevy.workspace = true\n",
  });
  assert.deepEqual(breaches(root), [
    "apps/batch/src/main.rs:1: batch is headless: no Bevy, no egui, no view",
    "apps/batch/Cargo.toml:2: batch is headless: no Bevy, no egui, no view",
  ]);
});

test("sandbox UI modules read through &Stage and mutate nothing", () => {
  const clean = repo({
    "apps/sandbox/src/panel.rs": "fn panel(stage: &Stage) { let _ = stage.sim.world.tick; }\n",
    "apps/sandbox/src/stage.rs": "fn act(sim: ResMut<SimState>) {}\n",
  });
  assert.deepEqual(breaches(clean), []);
  const dirty = repo({
    "apps/sandbox/src/editor.rs": "fn show(mut stage: Stage) {}\nfn f(s: ResMut<SimState>) {}\n",
  });
  assert.deepEqual(breaches(dirty), [
    "apps/sandbox/src/editor.rs:1: a UI module takes &Stage, never &mut Stage",
    "apps/sandbox/src/editor.rs:2: a UI module holds no ResMut<SimState>; ask Stage to act",
  ]);
});

test("a comment naming a banned thing is not a breach", () => {
  const root = repo({ "crates/view/src/lib.rs": "// no egui here, and resolve_hits stays in sim\n" });
  assert.deepEqual(breaches(root), []);
});
