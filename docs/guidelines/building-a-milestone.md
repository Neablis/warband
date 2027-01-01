# Building a milestone

Run by the `build-a-milestone` skill. This is the shape and the reasons.

```
design ──► plan session ──────► build session ─────────────► close session
           decisions            interface part first,       gate, retro, STATUS
           part 0 (prose)       then parallel parts         part 0 merges last
           decomposition map    review + measure alongside
                                one CI run on the top
                                Mitchell plays it
```

## 1. Plan

Every decision is settled with Mitchell before part 1, because the build then runs without them.
Decisions about how something looks or controls are shown, not described. The answers go in the
milestone file and the plan, on **part 0**: a prose-only draft PR that also tracks the gate and merges
last. The planning session ends with a hand-off.

Part 0 also carries the **subagent decomposition map** (template: `docs/plans/README.md`, wall:
`scripts/check-plan-decomposition.mjs`): one row per part with its single owner, exclusively owned
files, interface contracts, dependencies, worktree slot and branch, acceptance evidence and estimated
context, plus the interface-first part, critical path, integration order, shared files, and who
coordinates, reviews and measures. **If a part cannot be handed to a fresh subagent with only its
row, its contracts and its part section, it is not a part yet**: resplit it in the plan, not mid-build.

The lesson, recorded 2026-12-30: M5 was delegated whole to one coordinator, which spawned one small
child and did the rest serially. The plan's shape caused serial execution, because no part had an
owner, exclusive files or a contract to build against. Parallel work is deconstructed in part 0, so
it is organic, not improvised during the build.

## 2. Decompose

- **Interface-first.** Shared types, data schemas, commands and events are named in the map before
  building. When they need code to compile against, that is part 1, the 0.5 role (after the part 0
  plan, before the parallel parts; integer because branch and brief tooling counts parts that way),
  and parallel parts branch from it. A contract changes by a new sequenced part, never by two
  builders editing toward each other.
- **No shared-file edits in parallel.** `lib.rs` files, `content/tuning.ron`, the milestone file,
  `docs/STATUS.md` and anything else two parts would both touch are coordinator-sequenced: named
  under the map, owned by no row, changed by one dispatched owner at integration time. A builder who
  needs one reports it instead of editing it.
- **The DAG is the schedule.** Dependencies say what is parallel and what is sequential; the critical
  path is named so a delay there is visible. Parts integrate in the map's stack order
  (`stacked-prs.md`). A conflict between parts is a decomposition failure, recorded in the retro with
  the row that should have prevented it.
- **One owner, one context.** Each part fits one fresh subagent, about 15 files to read at most,
  with red-first tests and scoped, hash or matrix evidence in its row. Move-only and behavior
  commits are separate, so a diff never hides a rename inside a rule.
- **The coordinator never implements.** It owns interfaces, integration, CI, tuning decisions and
  merge order, and dispatches everything else. If it writes implementation anyway, the plan failed,
  and the retro records why and what row was missing.
- **Review and measurement run alongside, not after.** A fresh reviewer attacks each part as it
  lands: iteration order, dice draws, the sim wall, view holding no rules, and whether a golden hash
  change is justified by the rule that changed. A measurement subagent runs matrix, perf and fun
  measures in parallel from the interface part, so a broken number is caught while its owner is
  still the obvious fixer. Timing runs still go alone (below).

## 3. Build

One theme per part, one branch, one draft PR. A part branches from the last dependency in its
row's integration order, and its PR targets that branch; independent parts share the interface part as base and are
stacked in integration order as they land. The builder starts with a failing test and runs only
checks for the packages it touched. A new reviewer reads each part once, and again only after a
serious finding; a new builder fixes what it finds. Minor findings are fixed together at the end,
because every fix is merged up through each part above it. See `stacked-prs.md`.

Dispatch follows the DAG, bounded by the machine. Builders share it: two Bevy builds at once are
slower than one after the other, and any timing taken meanwhile is worthless. A new worktree starts
with nothing built: on a cloud machine with 4 cores, alone, on 2026-12-30, the tests outside `sim`
took 134 seconds from nothing and 51 with dependencies already there. So a milestone keeps two built
worktree slots and reuses them; the map assigns each part a slot. Review and non-timing measurement
run beside the builders.

A part that waits on Mitchell is parked, and the parts that do not depend on it go on. In M3 the fun
score was fixed, reviewed and finally removed over an afternoon, when it was already known to miss a
gate box only Mitchell could change.

Builders run unattended, so a hook refuses them a history rewrite instead of asking. In M3 one waited
80 minutes at that question overnight.

## Fast feedback: batches that do not get stuck

Playtest fix rounds follow the same decomposition as parts, at smaller scale. The failure this
prevents (2026-12-31, M6): one coordinator handed 8–12 fixes at once serialized them through
repeated Bevy builds, reported only at the end, and looked stuck for 40+ minutes at a time while
Mitchell waited to test. Quiet compiling, quiet stuck, and quiet dead are indistinguishable.

- **Fix batches are 2–3 related items.** Larger lists split into batches before dispatch, not
  during. Items whose files do not overlap go to parallel subagents; overlapping items queue.
- **Push code-complete, let CI verify in full.** A builder runs the targeted check for what it
  touched (see tiered verification in `testing.md`), pushes, and reports. Full suite and full
  matrix are gate/merge work, not iteration work; waiting on them locally is the stall.
- **Status every part, not every batch.** Each part reports when it lands: done, remaining,
  blocker. A subagent quiet for 15 minutes gets interrupted for status by the coordinator
  without Mitchell having to ask.
- **New feedback queues as the next batch.** It does not extend a running batch and move its
  finish line, unless it blocks Mitchell testing what is already pushed.
- **One goal per milestone.** Fixes that serve the milestone's goal (M6: ordering squads) are
  in; adjacent polish is named as drift, recorded deferred, and left for its own milestone.

## 4. Test and play

When every part is done, `main` is merged in from the bottom, the top PR is retargeted to `main` and
marked ready, and CI runs once. Then Mitchell plays (`playtesting.md`). Fixes go to the lowest part
they touch. For M1 and M2 this loop is the milestone: expect several rounds.

## 5. Close

A fresh session ticks the boxes with evidence, writes the retro and runs the close script. The retro
answers for the decomposition too: conflicts between parts, coordinator implementation, and parts
that could not be handed over from their row are plan failures, not builder ones. Mitchell merges the
top part, then part 0.

## Models

| Role | Model |
|---|---|
| Planning, the riskiest part's extra review, a decision the plan missed | Opus |
| Orchestrating once the plan exists, building, reviewing, measuring, closing | Sonnet |
| Reading CI logs | the cheapest |

On a rate limit, drop one tier and note it. Never retry in a loop.

## Hand-off

`/next-prompt` writes it. Hand off after planning, before the close, and mid-build only past about
200k of context and never while a subagent is running. A fresh session is cheaper than carrying a long
one, because every call re-reads everything before it.

## Verification tiers (Mitchell, 2026-12-31)

Fast feedback loops: scale verification to change size and impact.
UI/docs: lint plus targeted tests. Gameplay tweak: targeted sim tests
plus the win-matrix CI subset for relevant matchups. Full matrix and
full suite only at gate, merge, or nightly. Enough build and
no-regression evidence to playtest; do not run everything for a tweak.
