# Warband: operating manual

A single-player, top-down, 16-pixel warband simulator. The heart of it is a living chain of
command, where what you do in battle decides who you become, as a commander or a career soldier.
Mitchell owns the design, the merges and the word "fun". Agents plan, build, review and report.

## Invariants

A change that needs to break one of these stops and goes to Mitchell.

1. **`sim` never depends on Bevy**, directly or through another crate. (`scripts/check-sim-wall.mjs`,
   and `cargo tree` in CI)
2. **`view`, `sandbox`, `batch` and `game` hold no combat rules.** If it changes who wins, it belongs
   in `sim`.
3. **Players and AI use the same commands.** Nothing is possible, or forbidden, only because a
   person is holding the controls.
4. **The same seed gives the same fight** on the same build. `sim` counts steps, never reads a clock,
   and draws randomness only through `dice.rs`. Nothing iterates in an order that can vary.
5. **No relic, class or skill gets private code.** They are data made of shared primitives. A missing
   idea becomes a new general primitive.
6. **The game loads only Proven content.** Proven means tested, sane in batch runs, and Mitchell said
   it is fun. The sandbox loads everything.

## Map

```
content/          data the programs load: tuning, scenarios, music, ambience, sounds, later classes, skills, relics
crates/sim/       every rule, plain Rust       (invariants 1 and 4)
crates/view/      shared Bevy layer: drawing, light, sound, input
apps/sandbox/     the permanent testing program (invariant 2)
apps/batch/       runs fights with no graphics
apps/game/        the game, after the sandbox has earned it
scripts/          setup.sh, and process tools and checks in plain Node with no packages
docs/             design, decisions, milestones, plans, playtests, known issues
```

`apps/game/` is still to come.

## How work happens

- **Design, plan and build are separate sessions.** Each ends by handing off with the exact prompt
  and link for the next, then stops.
- **Milestones run in the order of `TODO.md`'s rows.** One at a time: a new one does not start while
  the last still has open PRs.
- **Building is delegated.** The main session coordinates and never writes code
  (`build-a-milestone`). Every milestone plan carries a subagent decomposition map on part 0, so
  parts build in parallel from fixed contracts (`docs/plans/README.md`). If you do work directly
  instead, say so and why.
- **A milestone is one stack of draft PRs.** The top one lands them all, after one full CI run and
  Mitchell's playtest (`docs/guidelines/stacked-prs.md`).
- **Discuss before building.** Challenge ideas that look weak. Show anything visual as a picture.
- **No guards for things not built.** If nothing can reach a case yet (no cleric, so no auto level
  into WIS; no guns, so a gun skill can be bought and never works), write no code for it.
- **A process rule should be a hook or a check**, with the outcome it should cause and a way to
  measure it. Prose is for what a machine cannot judge.

**A class, troop type, skill or ultimate** starts from `docs/specs/2026-12-29-class-roles-design.md`,
"How to use this guide".

## Definition of done

**Verification scales to the change**, judged by everything the branch changes, not the last commit:

| Tier | The branch changes | Run |
|---|---|---|
| 1 Prose | only `docs/`, `.claude/`, `.agents/`, root `*.md`, `.github/*.md`, or `*.md` in `crates/` and `apps/` that no Rust includes | Nothing. CI only reports `ci-ok` |
| 2 Scoped code | anything else | Tests and clippy for the packages touched, and `node scripts/lint.mjs` |
| 3 Final review | a milestone's top part | CI green on its current head, then Mitchell plays it |

`node --test "scripts/**/__tests__/**/*.test.mjs"` is the scoped run for a change in `scripts/`. CI
builds no Rust for a change to its `.mjs` files alone (`ci-gate.mjs` excepted).

Rust is written and reviewed by `docs/guidelines/rust.md`.

Done also means: every new test was seen failing first; anything skipped is written down as skipped;
defects left in are in `docs/known-issues/`; docs that the change made untrue are fixed in the same PR.

**A gate box is ticked with evidence or it stays open.** It is never ticked as "deferred". Only
Mitchell amends a gate.

**Fun is a gate, not a hope.** M1 and M2 close only when Mitchell has played them and says so.

## Costs

- CI minutes come out of one monthly allowance shared by every private repo on the account. Open PRs
  as **drafts**, and mark one ready only when you believe it is green. Never re-run a red job in the
  hope that it passes.
- CI's `workspace` job has a 15 minute budget (`scripts/ci-gate.mjs`) and warns above it. It builds
  Bevy from the cache `cache.yml` saves on `main`; after a week without use, run that workflow by hand.
- A first Bevy build takes minutes. Start it in the background and do something else. Two worktrees
  each build their own copy, so parallel builders are not free.
- Timing measurements are worthless while something else is compiling. Run them alone, in
  `--release`, and say what machine they ran on.

## Conventions

- Branches: `claude/m<N>-part<K>-<slug>` for a milestone part (`sunny/m<N>-part<K>-<slug>`
  where the plan names it, as M6 does), `claude/<slug>` or `sunny/<slug>` otherwise.
- Commits: `feat:`, `fix:`, `docs:`, `chore:`, `test:`; one logical change each. No secrets, no model
  ids, no private details.
- Engine versions are pinned exactly and change only between milestones.
- Rebase, amend and force-push only on a branch nobody else has built on. Never on a stack part.
- Records: ADRs are `ADR-NNN-<slug>.md`; known issues `KI-YYYYMMDD-<letter>-<slug>.md`. Merge `main`
  before picking a number.
- Files every session reads first have size budgets (`scripts/surface-size.mjs`). Near one, retire a
  rule (`docs/guidelines/retiring-a-rule.md`).

## Commands

| Command | For |
|---|---|
| `node scripts/state-digest.mjs` | where we are, with citations |
| `node scripts/milestones.mjs`, `node scripts/candidates.mjs` | the roadmap; unscheduled ideas |
| `node scripts/pr-digest.mjs` | what changed on open PRs since the last look |
| `node scripts/lint.mjs` | every check that needs no Rust |
| `scripts/setup.sh [--check]` | get a machine ready, or say what is missing (`docs/guidelines/cloud.md`) |
| `cargo clippy --profile ci -p <package> --all-targets -- -D warnings` | lint as CI does, with the quick build |
| `cargo test --profile ci -p <package>` | test a package other than `sim` |
| `cargo test --profile sim-test -p sim` | test `sim` as CI does |
| `node scripts/milestone.mjs close <M>` | the gate-close edits, as a preview until `--confirm` |
| `node scripts/session-metrics.mjs --milestone <transcript>` | the Spend block for a retro |
| `node scripts/brief.mjs <M> <part> [--fix <file>]` | the brief for one part, from its plan |
| `node scripts/mutants.mjs <base>` | edits to the branch's `sim` lines that no test catches |
