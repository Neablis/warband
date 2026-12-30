import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

// A machine with everything warband needs, faked, and no cargo-mutants. The
// script sits outside a checkout, so it asks for no pinned toolchain.
function check() {
  const root = mkdtempSync(join(tmpdir(), "wb-setup-"));
  const bin = join(root, "bin");
  mkdirSync(bin);
  mkdirSync(join(root, "scripts"));
  copyFileSync(new URL("../setup.sh", import.meta.url).pathname, join(root, "scripts", "setup.sh"));
  const fake = (name, body) => {
    writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`);
    chmodSync(join(bin, name), 0o755);
  };
  fake("dpkg-query", 'echo "install ok installed"');
  fake("xcode-select", "exit 0");
  fake("rustup", "exit 0");
  fake("node", "echo v24.0.0");
  return spawnSync("bash", [join(root, "scripts", "setup.sh"), "--check"], {
    encoding: "utf8",
    env: { HOME: root, PATH: `${bin}:/usr/bin:/bin` },
  });
}

test("--check mentions a missing cargo-mutants and still says ready", () => {
  const res = check();
  assert.match(res.stdout, /NOTE: cargo-mutants/);
  assert.match(res.stdout, /setup: ready/);
  assert.equal(res.status, 0, res.stdout);
});
