import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { unlinted } from "../check-workspace-lints.mjs";

const PACKAGE = '[package]\nname = "x"\n';

function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "wb-lints-"));
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  }
  return root;
}

test("a package that takes the workspace lints passes, in either spelling", () => {
  const root = repo({
    "crates/a/Cargo.toml": `${PACKAGE}\n[lints] # all of them\nworkspace = true\n`,
    "apps/b/Cargo.toml": `lints.workspace = true\n${PACKAGE}`,
  });
  assert.deepEqual(unlinted(root), []);
});

test("a package without them is named, under crates/ or apps/", () => {
  const root = repo({
    "crates/a/Cargo.toml": PACKAGE,
    "apps/game/Cargo.toml": `${PACKAGE}\n[lints.rust]\nunsafe_code = "allow"\n`,
    "apps/off/Cargo.toml": `${PACKAGE}\n[lints]\n# workspace = true\n\n[dependencies]\nserde.workspace = true\n`,
  });
  assert.deepEqual(unlinted(root), ["apps/game/Cargo.toml", "apps/off/Cargo.toml", "crates/a/Cargo.toml"]);
});
