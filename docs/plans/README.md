# Plans

A plan is the set of decisions a builder cannot make alone. It lives here while its milestone is open
and is deleted when the milestone closes; anything lasting moves to an ADR or a known issue first.

Every milestone plan has: the milestone and spec section; the subagent decomposition map below,
written on part 0 before any building; then per part its theme, its files with entry points and test
files, the interfaces later parts rely on, the tests that go red first with their exact values, and
what can be seen or played at the end. It names no function bodies unless the tests leave the
algorithm open. `scripts/check-plan-decomposition.mjs` walls the map's shape; the reasons are in
`docs/guidelines/building-a-milestone.md`.

## The decomposition map

One row per part. A part is ready only when a fresh subagent could build it from its row, the
contracts it names, and its `### Part K:` section, without asking the coordinator what to touch.

```markdown
## Subagent decomposition map

| Part | Owner | Files owned | Interface contracts | Depends on | Worktree / branch | Acceptance | Context |
|---|---|---|---|---|---|---|---|
| 1 | one fresh phase-implementer | `crates/sim/src/orders.rs` | `Order` enum, fixed here | none | wt-a / `claude/m6-part1-interfaces` | red-first contract tests; scoped sim tests; hashes unchanged | ~6 files |
| 2 | one fresh phase-implementer | `crates/sim/src/ai.rs` | uses `Order` from part 1, adds none | 1; parallel with 3 | wt-a / `claude/m6-part2-habits` | red-first habit tests; scoped sim tests; matrix row in the part | ~10 files |
| 3 | one fresh phase-implementer | `crates/view/src/orders.rs` | uses `Order` from part 1, adds none | 1; parallel with 2 | wt-b / `claude/m6-part3-orders-view` | red-first input tests; scoped view tests; picture in the PR | ~8 files |

- **Interface-first:** part 1 (the 0.5 role) lands the contracts before parallel parts start, or
  "none needed" with the existing contracts every part builds against.
- **Critical path:** the longest dependency chain, by part number.
- **Integration order:** every part once, in the stack order they merge upward in.
- **Shared files (coordinator-sequenced):** every `lib.rs` by full path (for example
  `crates/sim/src/lib.rs`), `content/tuning.ron`, the milestone file, `docs/STATUS.md`, and any
  other file two parts would both edit. No row owns one.
- **Coordinator:** interfaces, integration, CI, tuning, merge order. Never implementation.
- **Reviewer:** one fresh `part-reviewer` per part, and what it must attack in this milestone.
- **Measurement:** the subagent running matrix, perf or fun measures in parallel, from when.
```

Column rules:

- **Owner** is one subagent. Two owners means it is two parts.
- **Files owned** is exclusive: no path, and no folder holding another row's path, appears twice.
  A file two parts need is shared (below the table) or the parts are resplit.
- **Interface contracts** names the types, data schemas, commands and events fixed before parallel
  work starts, so builders compile against a contract, not against each other's half-finished code.
- **Depends on** is the DAG: `none`, or the part numbers that must land first, then what it may run
  parallel with. A part that depends on everything is a sign the contracts were not fixed first.
- **Worktree / branch** names a reused worktree slot (`wt-a`, `wt-b`) and the part's branch. Slots
  bound how many builders compile at once; the DAG says what may run at the same time.
- **Acceptance** is red-first tests, the scoped checks, and the hash, matrix, perf or fun evidence
  that proves the part, with exact values in the part section.
- **Context** estimates files the builder must read, about 15 at most. Over that, split the part.
