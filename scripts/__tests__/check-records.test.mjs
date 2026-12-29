import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { problems } from "../check-records.mjs";

function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "wb-records-"));
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  }
  return root;
}

const KI = "docs/known-issues/open/KI-20270105-a-guard-sticks.md";

test("well-named records pass, and README files are not records", () => {
  assert.deepEqual(
    problems(
      repo({
        "docs/architecture/ADR-001-one.md": "# ADR-001",
        "docs/architecture/README.md": "# Decisions",
        [KI]: "# KI-20270105-a: guard sticks\n",
        "docs/known-issues/README.md": "# Known issues",
      }),
    ),
    [],
  );
});

test("two ADRs on one number are named", () => {
  const found = problems(repo({ "docs/architecture/ADR-002-a.md": "", "docs/architecture/ADR-002-b.md": "" }));
  assert.equal(found.length, 1);
  assert.match(found[0], /ADR-002 is used by both .*ADR-002-a\.md and .*ADR-002-b\.md/);
});

test("one known issue in two folders, a bad name and a heading that disagrees are each reported", () => {
  const moved = problems(repo({ [KI]: "# KI-20270105-a x", [KI.replace("open", "resolved")]: "# KI-20270105-a x" }));
  assert.match(moved[0], /KI-20270105-a is used by both/);
  assert.match(problems(repo({ "docs/known-issues/open/guard.md": "" }))[0], /name it KI-YYYYMMDD/);
  assert.match(problems(repo({ [KI]: "# KI-20270105-b: guard sticks" }))[0], /must start with KI-20270105-a/);
});
