# Developing Warband

The technical companion to the [README](README.md): how the repo is laid out, the rules a
change may not break, and how work here is planned, built, and verified. The operating
manual every session reads first is [AGENTS.md](AGENTS.md); this page is the map into it
and the guidelines under `docs/`.

## Setup

Install Node 24 or newer, then:

```sh
scripts/setup.sh           # installs what is missing, Rust included; safe to run again
scripts/setup.sh --check   # changes nothing, says what is missing
```

The Rust version is pinned in `rust-toolchain.toml`. Working from a cloud session:
[docs/guidelines/cloud.md](docs/guidelines/cloud.md).

## Run it

```sh
make build                      # builds the sandbox (release)
make play                       # champion against ten
make play SCENARIO=crowd-500    # any other scenario in content/scenarios/
make shot SCENARIO=duel         # a picture of a step, in target/shot.png
```

`make` alone lists these. The sandbox opens on the game-facing panels: controls, the
battle selector (scenarios, plus generating a battle from `BattlefieldSpec` inputs), and
this battle's controls. `--debug` adds the fine-tuning surface: the scenario editor, the
run-many batch panel, tuning sliders, declutter and examine toggles, and frame times.
`--panel editor|run-many|tuning` implies `--debug`; `--shot <png> --at-step <n>` renders
that step of a fight and exits, which is how the README media was captured. In a shot's
fight nobody is at the controls, so the AI stands in for the possessed fighter at their
own skill and both commanders decide — the camera follows someone fighting, not someone
standing still. `--shot-count <n> --shot-every <steps>` captures a numbered frame
sequence in one run, for GIFs; pick a step where the armies are already in contact.
Forest canopy fades where troops stand; `--canopy-fade auto|full|off` (or the declutter
toggle under `--debug`) sets how that is paid for in a big battle — auto degrades the
update rate as tiles × standing grows, off pins the canopy at a readable veil and stops
measuring. `cargo run --release -p view --example canopy_bench` measures the fade at 500
standing.

## Layout

```
content/          data the programs load: tuning, scenarios, music, ambience, sounds
crates/sim/       every combat rule, plain Rust, no engine dependency
crates/view/      shared Bevy layer: drawing, light, sound, input
apps/sandbox/     the permanent testing program: play, generate, tune, measure
apps/batch/       runs fights with no graphics, thousands at a time
apps/game/        the game, after the sandbox has earned it (still to come)
scripts/          setup and process tools/checks, plain Node, no packages
docs/             design, decisions, milestones, plans, playtests, known issues
```

## Invariants

A change that needs to break one of these stops and goes to Mitchell, who owns the design,
the merges, and the word "fun".

1. **`sim` never depends on Bevy**, directly or through another crate.
2. **`view`, `sandbox`, `batch`, and `game` hold no combat rules.** If it changes who
   wins, it belongs in `sim`.
3. **Players and AI use the same commands.** Nothing is possible, or forbidden, only
   because a person is holding the controls. (One named exception: the possessed soldier
   never routs; their squad still can.)
4. **The same seed gives the same fight** on the same build. `sim` counts steps, never
   reads a clock, and draws randomness only through its dice module.
5. **No relic, class, or skill gets private code.** They are data made of shared
   primitives; a missing idea becomes a new general primitive.
6. **The game loads only Proven content** — tested, sane in batch runs, and Mitchell said
   it is fun. The sandbox loads everything.

## How work happens

- **Milestones, one goal each.** The roadmap is [TODO.md](TODO.md); each milestone has a
  file in `docs/milestones/` with scope, decisions, and an exit gate. A gate box is ticked
  with evidence or it stays open. Design, plan, and build are separate sessions.
- **Building is delegated and decomposed.** A milestone plan carries a decomposition map:
  single-owner parts, exclusively owned files, interface contracts fixed before parts
  start, parallel parts in separate worktrees. The coordinator integrates; it does not
  implement. See [docs/guidelines/building-a-milestone.md](docs/guidelines/building-a-milestone.md)
  and [docs/plans/README.md](docs/plans/README.md).
- **One stack of draft PRs per milestone.** The top lands them all after CI and a
  playtest. See [docs/guidelines/stacked-prs.md](docs/guidelines/stacked-prs.md).
- **Fast feedback.** Fix batches cap at two or three related items, parts report status,
  and anything quiet for about fifteen minutes gets interrupted. Verification scales to
  the change (below); CI carries the full check while iterating.

## Verification

| Tier | The branch changes | Run |
|---|---|---|
| 1 Prose | only `docs/`, root `*.md`, and similar | Nothing; CI reports `ci-ok` |
| 2 Scoped code | anything else | Tests and clippy for the packages touched, plus `node scripts/lint.mjs` |
| 3 Final review | a milestone's top part | CI green on its current head, then Mitchell plays it |

Useful commands:

```sh
node scripts/state-digest.mjs        # where we are, with citations
node scripts/milestones.mjs          # the roadmap
node scripts/lint.mjs                # every check that needs no Rust
cargo test --profile sim-test -p sim # the simulation suite, as CI runs it
cargo clippy --profile ci -p <pkg> --all-targets -- -D warnings
```

At close-out, run the full relevant suite locally with `--no-fail-fast` before the first
fix push, so every failing layer surfaces in one run instead of one per CI cycle. CI
minutes come from one shared allowance: open PRs as drafts, mark ready only when believed
green, never re-run a red job hoping it passes.

## Guidelines and records

- [Rust](docs/guidelines/rust.md) — how Rust here is written and reviewed
- [Testing](docs/guidelines/testing.md), [commenting](docs/guidelines/commenting.md),
  [playtesting](docs/guidelines/playtesting.md)
- [Working a review](docs/guidelines/working-a-review.md),
  [writing a retro](docs/guidelines/writing-a-retro.md),
  [retiring a rule](docs/guidelines/retiring-a-rule.md)
- [Architecture decisions](docs/architecture/) — ADRs, numbered; merge `main` before
  picking a number
- [Known issues](docs/known-issues/) — defects left in, recorded with severity and date
- [Design specs](docs/specs/) — the game design and the systems under it; a class, troop
  type, skill, or ultimate starts from the class-roles guide there
- [Status](docs/STATUS.md) — the resume-from-here file; a stale line is worse than a
  missing one
