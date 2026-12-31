# Architecture grounding: an M4 extension before M5

Status: plan Mitchell asked for 2026-12-30 ("save it as a plan, then start on this
as an extension to m4 to put us on a solid grounding before m5"). PR #42 merged
2026-12-30; `main` verified fresh via the GitHub API at
`2c66a756c9ebac6236b22bef8bf864d1f69cfaa8` before measuring. The local checkout's
tree matched that main tree exactly (`5e67cd1...`), so the numbers below are
main's numbers. Nothing in this stack merges without Mitchell's explicit word;
every part is a draft PR, and drafts run no CI (`docs/guidelines/stacked-prs.md`).

This is a cleanup, not a milestone: no rule, number, scenario or tuning changes.
The proof is that the golden hashes in `crates/sim/tests/golden.rs` are cited
unchanged in every PR body and the golden test passes on every part.

## Measured on main (production vs test lines)

Production lines = lines before the first `#[cfg(test)]` module in the file;
test lines = the rest. Sibling `*_tests.rs` files (introduced by this stack) are
test-only and never count as production.

| File | Production | Test | Note |
|---|---:|---:|---|
| `apps/sandbox/src/main.rs` | 1392 | 1455 | cli + stage + panel + tests in one file |
| `crates/sim/src/battle.rs` | 1217 | 80 | stats and anomaly hunting together |
| `apps/batch/src/main.rs` | 1131 | 300 | runner + text + JSON together |
| `apps/sandbox/src/log.rs` | 1109 | 807 | replay + narration + tests together |
| `crates/sim/src/ai.rs` | 1977 | 0 | grandfathered; splits in the AI milestone |
| `crates/sim/src/combat.rs` | 952 | 0 | grandfathered until touched |
| `crates/sim/src/fun.rs` | 881 | 0 | grandfathered until touched |
| `crates/sim/src/stats.rs` | 898 | 0 | grandfathered until touched |
| `crates/view/src/draw.rs` | 847 | 497 | sprites + fighter drawing together |
| `crates/view/src/input.rs` | 740 | 1069 | 740 production needs a real split, not just tests out |
| `crates/view/src/figure.rs` | 635 | 234 | grandfathered until touched |
| `crates/sim/src/scenario_file.rs` | 634 | 0 | grandfathered until touched |
| `crates/sim/src/arrows.rs` | 612 | 101 | grandfathered until touched |
| `apps/sandbox/src/editor.rs` | 528 | 130 | over the 510 warning line, under the cap |
| `crates/sim/src/world.rs` | 527 | 17 | over the warning line, under the cap |
| `apps/sandbox/src/session.rs` | 306 | 366 | healthy; listed because it was measured |
| `crates/sim/src/troops.rs` | 154 | 0 | M4 growth is data, not code sprawl |
| `crates/sim/src/skills.rs` | 247 | 0 | same: tables and one profile function |

`troops.rs` (154) and `skills.rs` (247) are the good news: M4's content landed
as data. The sprawl is in the older reporting and shell files, which is exactly
what M5 would otherwise build on.

## Layer rules (the walls this stack adds)

- **`view` may import read-only `sim` data types** — `Intent`, `Event`,
  `Caught`, fighters, tuning values — because drawing a fight means reading
  what the fight did. `view` may not use `egui`/`bevy_egui` (panels are the
  sandbox's job, not the shared layer's) and may not execute rules:
  `advance_stances`, `apply_commands`, `resolve_hits`, `regenerate`, and the
  AI entry points (`ai::act`, and today's public `ai::decide`) are banned by
  name. If it changes who wins, it belongs in `sim` (AGENTS.md invariant 2).
- **`batch` uses no Bevy, no egui, no `view`.** It is the headless runner; the
  day it needs a window it is a different program. Checked in source and in
  `apps/batch/Cargo.toml`.
- **Sandbox UI modules** (`panel`, `editor`, `many`, `controls`) hold no
  `ResMut<SimState>`, no `&mut Stage` / `mut stage`, and do not mutate the
  world. They read through `&Stage` and return what was asked for; `Stage::act`
  (in `stage.rs`) is the one place an ask becomes a change. Read-only `&Stage`
  is explicitly allowed — the examine window and controls tab already work
  that way.

`scripts/check-layer-walls.mjs` is a grep tripwire, and grep is brittle: it
strips `//` comments, matches names, and cannot see a rename, a re-export, or a
macro that expands to a banned call. It catches the honest mistake on the day
it is typed, which is most of them. The structural backstop is Cargo itself:
`view` has no `bevy_egui` dependency and `batch` has no `bevy`/`view`
dependency, so those two walls fail to compile, not just to lint. The sim wall
(`scripts/check-sim-wall.mjs` plus `cargo tree` in CI) is unchanged.

## Size guardrail

`scripts/code-size.mjs`: 600 production lines is the cap, 510 warns. Files
already over the cap on main are grandfathered at their exact measured count —
growth of even one line fails, and shrinking below the grandfathered count
also fails until the entry is lowered or removed in the same PR, so the list
only ever ratchets down. `fun.rs`, `ai.rs` and `combat.rs` stay grandfathered
until a milestone touches them for another reason; `ai.rs` splits in the AI
milestone, where its seams will be redrawn anyway. Splitting a file nobody is
changing, just to satisfy a number, is churn with regression risk and no
reader.

## Tests live beside, not inside

Inline `#[cfg(test)]` modules move to sibling `*_tests.rs` files pulled in with
`#[path = "..._tests.rs"]`. A child module still sees private items through
`use super::*`, so no private item is ever made `pub` (or `pub(crate)`) just
to satisfy a test. That rule is the point: the day a test needs a wider
surface, the surface is wrong, not the test.

## The stack (grouped by responsibility)

Move-only commits are separate from function breakups in every part, so a
reviewer can check "same code, new address" without also checking new logic.
Determinism is preserved by construction: no iteration order changes, no
sorting changes, no float changes — code moves verbatim, and the golden hashes
prove it.

1. **Guardrails + this plan** (scripts only): `code-size.mjs`,
   `check-layer-walls.mjs`, their tests, wired into `scripts/lint.mjs`.
2. **sim**: `battle.rs` → `battle/{mod,stats,anomalies}.rs` (+ tests sibling).
   Public paths (`sim::battle::Report` etc.) unchanged via re-exports.
3. **view**: `draw.rs` → `draw/{mod,sprites}.rs`, `fighters` broken up;
   `input.rs` → `input/{mod,gather}.rs`, tests to `input_tests.rs` (740 production lines: tests out alone would not clear the cap).
4. **apps**: `batch` main → `{main,runner,format_text,format_json}.rs`;
   `log.rs` → `log/{mod,replay,narrate,tests}.rs`, `account` broken up;
   sandbox `main.rs` → `{main,cli,stage,panel,main_tests}.rs`, `panel`
   broken up.
5. **clippy `too_many_lines` at 120** (`clippy.toml`, both copies) once the
   splits make it pass, with targeted breakups only where a function is still
   over (`account`, `fighters`, `panel`, `Report::of` are the known ones).
   If 120 cannot pass without contorting a grandfathered file, this part
   reports that instead of forcing it.

Each part: scoped tests + clippy for the packages touched, `node
scripts/lint.mjs`, golden hashes cited unchanged, sizes before/after in the PR
body. CI runs only when Mitchell marks the top ready — drafts skip it, per
the cost rules in AGENTS.md.
