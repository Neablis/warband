import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { problems } from "../check-plan-decomposition.mjs";

function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "wb-plans-"));
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  }
  return root;
}

const PLAN = `# Plan: M6, the company

## Subagent decomposition map

| Part | Owner | Files owned | Interface contracts | Depends on | Worktree / branch | Acceptance | Context |
|---|---|---|---|---|---|---|---|
| 1 | one fresh phase-implementer | \`crates/sim/src/orders.rs\`, \`crates/sim/src/orders_tests.rs\` | \`Order\` enum and \`World::order\` signature, fixed here | none | wt-a / \`claude/m6-part1-interfaces\` | red-first contract tests; scoped sim tests; hashes unchanged | ~6 files |
| 2 | one fresh phase-implementer | \`crates/sim/src/ai.rs\` | uses \`Order\` from part 1, adds none | 1; parallel with 3 | wt-a / \`claude/m6-part2-habits\` | red-first habit tests; scoped sim tests; matrix row named in the part | ~10 files |
| 3 | one fresh phase-implementer | \`crates/view/src/orders.rs\` | uses \`Order\` from part 1, adds none | 1; parallel with 2 | wt-b / \`claude/m6-part3-orders-view\` | red-first input tests; scoped view tests; picture in the PR | ~8 files |

- **Interface-first:** part 1 lands the contracts before parts 2 and 3 start.
- **Critical path:** 1 then 2.
- **Integration order:** 1, 2, 3.
- **Shared files (coordinator-sequenced):** \`crates/sim/src/lib.rs\`, \`content/tuning.ron\`, the milestone file and \`docs/STATUS.md\`; no parallel part edits them.
- **Coordinator:** interfaces, integration, CI, tuning and merge order only; never implementation.
- **Reviewer:** one fresh part-reviewer per part, adversarial on determinism, layers and hashes.
- **Measurement:** one measurement subagent in parallel from part 1, matrix and fun measures per part.

### Part 1: interfaces

Red first: the contract tests.

### Part 2: habits

Red first: the habit tests.

### Part 3: orders seen

Red first: the input tests.
`;

const at = (plan, name = "2027-01-05-m6-the-company.md") =>
  repo({ [`docs/plans/${name}`]: plan });

test("a milestone plan with a complete decomposition map passes", () => {
  assert.deepEqual(problems(at(PLAN)), []);
});

test("existing plans are grandfathered and non-milestone plans are exempt", () => {
  const root = repo({
    "docs/plans/2026-12-30-m4-the-first-troops.md": "# Plan: M4, the first troops\n",
    "docs/plans/2026-12-30-architecture-grounding.md": "# Architecture grounding\n",
    "docs/plans/README.md": "# Plans\n",
  });
  assert.deepEqual(problems(root), []);
});

test("a new milestone plan with no map, or a map after the parts, fails", () => {
  assert.match(problems(at("# Plan: M6, the company\n\n### Part 1: x\n"))[0], /no "## Subagent decomposition map"/);
  const late = "# Plan: M6, the company\n\n### Part 1: x\n\n## Subagent decomposition map\n";
  assert.ok(problems(at(late)).some((p) => /before the first part/.test(p)));
});

test("a missing column, a part with no row and a placeholder cell are each reported", () => {
  const noColumn = PLAN.replace(" | Context |", " | Size |");
  assert.ok(problems(at(noColumn)).some((p) => /columns must be exactly/.test(p)));
  const noRow = PLAN.replace(/^\| 3 \|.*\n/m, "");
  assert.ok(problems(at(noRow)).some((p) => /part 3 has no row/.test(p)));
  const placeholder = PLAN.replace("~10 files", "TBD");
  assert.ok(problems(at(placeholder)).some((p) => /placeholder/.test(p)));
});

test("overlapping file ownership, a shared file in a row and an oversized part fail", () => {
  const overlap = PLAN.replace("`crates/view/src/orders.rs`", "`crates/sim/src/`");
  assert.ok(problems(at(overlap)).some((p) => /owned by both part 1 and part 3/.test(p)));
  const shared = PLAN.replace("`crates/sim/src/ai.rs`", "`crates/sim/src/lib.rs`");
  assert.ok(problems(at(shared)).some((p) => /shared file .* part 2/.test(p)));
  const big = PLAN.replace("~10 files", "~22 files");
  assert.ok(problems(at(big)).some((p) => /over the ~15-file/.test(p)));
});

test("unknown or cyclic dependencies and a partial integration order fail", () => {
  const unknown = PLAN.replace("| 1; parallel with 3 |", "| 9; parallel with 3 |");
  assert.ok(problems(at(unknown)).some((p) => /depends on part 9/.test(p)));
  const cycle = PLAN.replace("| none | wt-a", "| 2 | wt-a");
  assert.ok(problems(at(cycle)).some((p) => /cycle/.test(p)));
  const partial = PLAN.replace("**Integration order:** 1, 2, 3.", "**Integration order:** 1, 2.");
  assert.ok(problems(at(partial)).some((p) => /integration order must name every part/.test(p)));
});

test("a sunny part branch passes the same wall as a claude one", () => {
  assert.deepEqual(problems(at(PLAN.replaceAll("claude/m6-part", "sunny/m6-part"))), []);
});

test("a branch that is not this part's, and acceptance with no red-first evidence, fail", () => {
  const branch = PLAN.replace("claude/m6-part2-habits", "claude/m6-part3-habits");
  assert.ok(problems(at(branch)).some((p) => /worktree \/ branch must name/i.test(p)));
  const acceptance = PLAN.replace("red-first habit tests; scoped sim tests; matrix row named in the part", "it works");
  assert.ok(problems(at(acceptance)).some((p) => /acceptance must name its red-first/.test(p)));
});
